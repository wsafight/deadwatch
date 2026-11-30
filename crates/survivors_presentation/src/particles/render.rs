use super::{ParticleField, buffer::Particle};
use crate::WorldCamera;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};

#[derive(Component)]
pub(super) struct ParticleBatch;

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let material = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(glow_texture())),
        base_color: Color::linear_rgb(2.4, 2.4, 2.4),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        ParticleBatch,
        Mesh3d(meshes.add(empty_mesh())),
        MeshMaterial3d(material),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
    ));
}

fn glow_texture() -> Image {
    let side = 32;
    let mut pixels = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let point =
                (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) / side as f32 * 2.0 - Vec2::ONE;
            let alpha = (1.0 - point.length_squared()).max(0.0).powi(2);
            pixels.extend_from_slice(&[255, 255, 255, (alpha * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

pub(super) fn empty_mesh() -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3]; 4])
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0; 2]; 4])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0; 4]; 4])
    .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
}

pub(super) fn draw(
    field: Res<ParticleField>,
    cameras: Query<&GlobalTransform, With<WorldCamera>>,
    mut batches: Query<(&Mesh3d, &mut Visibility), With<ParticleBatch>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Ok((handle, mut visibility)) = batches.single_mut() else {
        return;
    };
    let Some(camera) = cameras.iter().next().filter(|_| !field.is_empty()) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let Some(mut mesh) = meshes.get_mut(&handle.0) else {
        return;
    };
    write_mesh(&mut mesh, &field.particles, *camera.right(), *camera.up());
    visibility.set_if_neq(Visibility::Visible);
}

fn corners(particle: &Particle, right: Vec3, up: Vec3) -> [[f32; 3]; 4] {
    let direction = Vec2::new(particle.velocity.dot(right), particle.velocity.dot(up))
        .try_normalize()
        .unwrap_or(Vec2::Y);
    let size = particle.size * (1.0 - particle.fraction() * 0.65);
    let long = (right * direction.x + up * direction.y) * size * particle.stretch;
    let short = (right * -direction.y + up * direction.x) * size;
    [-long - short, -long + short, long + short, long - short]
        .map(|offset| (particle.position + offset).to_array())
}

pub(super) fn write_mesh(mesh: &mut Mesh, particles: &[Particle], right: Vec3, up: Vec3) {
    // Reuse all attribute/index capacities. Only active quads are uploaded and drawn.
    for (attribute, values) in mesh.attributes_mut() {
        match values {
            VertexAttributeValues::Float32x3(values)
                if attribute.id == Mesh::ATTRIBUTE_POSITION.id =>
            {
                values.clear();
                for particle in particles {
                    values.extend_from_slice(&corners(particle, right, up));
                }
            }
            VertexAttributeValues::Float32x3(values) => {
                values.resize(particles.len() * 4, [0.0; 3]);
                values.fill(right.cross(up).to_array());
            }
            VertexAttributeValues::Float32x4(values) => {
                values.clear();
                for particle in particles {
                    let color = particle.colors[0]
                        .lerp(particle.colors[1], particle.fraction())
                        .to_array();
                    values.extend_from_slice(&[color; 4]);
                }
            }
            VertexAttributeValues::Float32x2(values) => {
                values.clear();
                for _ in particles {
                    values.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
                }
            }
            _ => unreachable!("particle batch owns its vertex format"),
        }
    }
    if let Some(Indices::U32(indices)) = mesh.indices_mut() {
        indices.clear();
        for index in 0..particles.len() as u32 {
            let base = index * 4;
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
}
