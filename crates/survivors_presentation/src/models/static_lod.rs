use super::*;
use bevy::mesh::{
    VertexAttributeValues,
    skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
};
use std::collections::HashMap;

type StaticPart = (Handle<Mesh>, Handle<StandardMaterial>);
#[derive(Resource, Default)]
pub(super) struct StaticCache(HashMap<usize, Vec<StaticPart>>);

#[derive(Component)]
pub struct StaticActor {
    root: Entity,
    kind: usize,
    pub(super) mesh: Handle<Mesh>,
    pub(super) material: Handle<StandardMaterial>,
    pub(super) height: f32,
}

/// Bake one ready pose per catalog entry, not one mesh per enemy. Shared static geometry
/// retains the original materials but needs neither joints nor animation players.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn capture(
    mut cache: ResMut<StaticCache>,
    actors: Query<(&ActorModel, &GlobalTransform), With<ModelReady>>,
    children: Query<&Children>,
    parts: Query<(
        &Mesh3d,
        &MeshMaterial3d<StandardMaterial>,
        &GlobalTransform,
        Option<&SkinnedMesh>,
    )>,
    transforms: Query<&GlobalTransform>,
    inverse_binds: Res<Assets<SkinnedMeshInverseBindposes>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (model, actor_transform) in &actors {
        if cache.0.contains_key(&model.kind) {
            continue;
        }
        let inverse = actor_transform.to_matrix().inverse();
        let mut merged: Vec<(Mesh, Handle<StandardMaterial>)> = Vec::new();
        let mut complete = true;
        for child in children.iter_descendants(model.child) {
            let Ok((handle, material, transform, skin)) = parts.get(child) else {
                continue;
            };
            let Some(mut mesh) = meshes.get(&handle.0).cloned() else {
                complete = false;
                break;
            };
            let baked = if let Some(skin) = skin {
                let Some(binds) = inverse_binds.get(&skin.inverse_bindposes) else {
                    complete = false;
                    break;
                };
                let matrices: Option<Vec<_>> = skin
                    .joints
                    .iter()
                    .enumerate()
                    .map(|(i, joint)| {
                        Some(inverse * transforms.get(*joint).ok()?.to_matrix() * *binds.get(i)?)
                    })
                    .collect();
                matrices.is_some_and(|matrices| bake_skin(&mut mesh, &matrices))
            } else {
                mesh.transform_by(Transform::from_matrix(inverse * transform.to_matrix()));
                true
            };
            if !baked {
                complete = false;
                break;
            }
            if let Some((previous, _)) = merged.iter_mut().find(|(_, m)| *m == material.0) {
                if previous.merge(&mesh).is_err() {
                    complete = false;
                    break;
                }
            } else {
                merged.push((mesh, material.0.clone()));
            }
        }
        if complete && !merged.is_empty() {
            info!(
                "Cached static actor {}: {} shared material batches",
                model.kind,
                merged.len()
            );
            cache.0.insert(
                model.kind,
                merged
                    .into_iter()
                    .map(|(mesh, material)| (meshes.add(mesh), material))
                    .collect(),
            );
        }
    }
}

fn bake_skin(mesh: &mut Mesh, matrices: &[Mat4]) -> bool {
    let Some(VertexAttributeValues::Uint16x4(joints)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)
    else {
        return false;
    };
    let Some(VertexAttributeValues::Float32x4(weights)) =
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)
    else {
        return false;
    };
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return false;
    };
    if joints.len() != positions.len() || weights.len() != positions.len() {
        return false;
    }
    let Some(transforms): Option<Vec<_>> = joints
        .iter()
        .zip(weights)
        .map(|(j, w)| {
            let mut matrix = Mat4::ZERO;
            for (&joint, &weight) in j.iter().zip(w) {
                if !weight.is_finite() {
                    return None;
                }
                if weight != 0.0 {
                    matrix += *matrices.get(usize::from(joint))? * weight;
                }
            }
            Some(matrix)
        })
        .collect()
    else {
        return false;
    };
    let positions: Vec<[f32; 3]> = positions
        .iter()
        .zip(&transforms)
        .map(|(p, m)| m.transform_point3(Vec3::from_array(*p)).to_array())
        .collect();
    if let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
    {
        let normals: Vec<[f32; 3]> = normals
            .iter()
            .zip(&transforms)
            .map(|(n, m)| {
                m.inverse()
                    .transpose()
                    .transform_vector3(Vec3::from_array(*n))
                    .normalize_or_zero()
                    .to_array()
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.remove_attribute(Mesh::ATTRIBUTE_JOINT_INDEX);
    mesh.remove_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT);
    mesh.remove_attribute(Mesh::ATTRIBUTE_TANGENT);
    true
}

#[allow(clippy::type_complexity)]
pub(super) fn display(
    mut commands: Commands,
    cache: Res<StaticCache>,
    actors: Query<
        (
            Entity,
            &ModelActor,
            Option<&ModelReady>,
            Option<&StaticActor>,
            Option<&Mesh3d>,
            Option<&MeshMaterial3d<StandardMaterial>>,
            Option<&ActorModel>,
        ),
        With<WorldPosition>,
    >,
    mut visuals: Query<&mut WorldVisual>,
    mut visibility: Query<&mut Visibility>,
    inactive: Query<(Entity, &StaticActor), Or<(Without<WorldPosition>, Without<ModelActor>)>>,
) {
    for (entity, fallback) in &inactive {
        commands.entity(fallback.root).despawn();
        commands.entity(entity).remove::<StaticActor>();
    }
    for (entity, actor, ready, fallback, mesh, material, rig) in &actors {
        if let Some(fallback) = fallback {
            if actor.0 != fallback.kind {
                commands.entity(fallback.root).despawn();
                commands.entity(entity).remove::<StaticActor>();
                continue;
            }
            if let Ok(mut visible) = visibility.get_mut(fallback.root) {
                visible.set_if_neq(if ready.is_some() {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
            }
        } else {
            let Some(parts) = cache.0.get(&actor.0) else {
                continue;
            };
            let proxy = rig
                .map(|r| {
                    (
                        r.proxy_mesh.clone(),
                        r.proxy_material.clone(),
                        r.proxy_height,
                    )
                })
                .or_else(|| {
                    Some((
                        mesh?.0.clone(),
                        material?.0.clone(),
                        visuals.get(entity).ok()?.center_height,
                    ))
                });
            let Some((mesh, material, height)) = proxy else {
                continue;
            };
            let root = commands
                .spawn((
                    Transform::default(),
                    if ready.is_some() {
                        Visibility::Hidden
                    } else {
                        Visibility::Inherited
                    },
                ))
                .with_children(|root| {
                    for (mesh, material) in parts {
                        root.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                    }
                })
                .id();
            commands.entity(entity).add_child(root).insert(StaticActor {
                root,
                kind: actor.0,
                mesh,
                material,
                height,
            });
        }
        if (ready.is_some() || cache.0.contains_key(&actor.0))
            && (mesh.is_some() || material.is_some())
        {
            commands
                .entity(entity)
                .remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>();
            if let Ok(mut visual) = visuals.get_mut(entity)
                && visual.center_height != 0.0
            {
                visual.center_height = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bakes_joint_translation_and_removes_skin_attributes() {
        let mut mesh = Mesh::from(Cuboid::from_length(1.0));
        let count = mesh.count_vertices();
        let before = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()[0];
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(vec![[0; 4]; count]),
        );
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_JOINT_WEIGHT,
            vec![[1.0, 0.0, 0.0, 0.0]; count],
        );
        assert!(bake_skin(&mut mesh, &[Mat4::from_translation(Vec3::Y)]));
        let after = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()[0];
        assert_eq!(Vec3::from_array(after), Vec3::from_array(before) + Vec3::Y);
        assert!(mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX).is_none());
    }
    #[test]
    fn static_models_survive_rig_switches_and_cleanup_with_pooling() {
        let mut app = App::new();
        let mut cache = StaticCache::default();
        cache
            .0
            .insert(1, vec![(Handle::default(), Handle::default())]);
        app.insert_resource(cache).add_systems(Update, display);
        let actor = app
            .world_mut()
            .spawn((
                ModelActor(1),
                WorldPosition::default(),
                WorldVisual::at_height(14.0),
                Mesh3d(Handle::default()),
                MeshMaterial3d::<StandardMaterial>(Handle::default()),
            ))
            .id();
        app.update();
        let root = app.world().get::<StaticActor>(actor).unwrap().root;
        assert!(app.world().get::<Mesh3d>(actor).is_none());
        assert_eq!(
            app.world().get::<WorldVisual>(actor).unwrap().center_height,
            0.0
        );
        app.world_mut().entity_mut(actor).insert(ModelReady);
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(root).unwrap(),
            Visibility::Hidden
        );
        app.world_mut().entity_mut(actor).remove::<ModelReady>();
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(root).unwrap(),
            Visibility::Inherited
        );
        app.world_mut().entity_mut(actor).remove::<WorldPosition>();
        app.update();
        assert!(app.world().get_entity(root).is_err());
        assert!(app.world().get::<StaticActor>(actor).is_none());
    }
}
