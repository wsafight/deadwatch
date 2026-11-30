use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::glow;
use survivors_presentation::{WorldVisual, world_transform};
use crate::game::{
    Collider, OrbitingWeapon, Projectile, WeaponBehavior, WeaponCatalog, WeaponDefinition,
    WorldPosition,
};

#[derive(Resource)]
pub(super) struct WeaponVisuals(Vec<WeaponVisual>);

struct WeaponVisual {
    id: String,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    shape: WeaponShape,
}

#[derive(Clone, Copy, PartialEq)]
enum WeaponShape {
    Projectile(f32),
    Orbital(f32),
}

impl WeaponShape {
    fn mesh(self) -> Mesh {
        match self {
            Self::Projectile(radius) => Sphere::new(radius).into(),
            Self::Orbital(radius) => Cuboid::new(radius * 0.75, 7.0, radius * 3.8).into(),
        }
    }

    fn from_weapon(weapon: &WeaponDefinition) -> Self {
        match (weapon.id.as_str(), &weapon.behavior) {
            ("sword", WeaponBehavior::Projectile(definition)) => {
                WeaponShape::Orbital(definition.radius)
            }
            (_, WeaponBehavior::Projectile(definition)) => {
                WeaponShape::Projectile(definition.radius)
            }
            (_, WeaponBehavior::Orbital(definition)) => WeaponShape::Orbital(definition.radius),
        }
    }
}

pub(super) fn setup_weapon_assets(
    mut commands: Commands,
    catalog: Res<WeaponCatalog>,
    existing: Option<Res<WeaponVisuals>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if existing.is_some() && !catalog.is_changed() {
        return;
    }
    let colors = [
        Color::srgb(1.0, 0.78, 0.12),
        Color::srgb(0.45, 0.77, 1.0),
        Color::srgb(1.0, 0.44, 0.18),
        Color::srgb(0.35, 1.0, 0.72),
        Color::srgb(0.90, 0.92, 0.96),
        Color::srgb(0.86, 0.36, 0.20),
    ];
    let assets = catalog
        .weapons
        .iter()
        .enumerate()
        .map(|(index, weapon)| {
            let shape = WeaponShape::from_weapon(weapon);
            let previous = existing
                .as_ref()
                .and_then(|assets| assets.0.iter().find(|asset| asset.id == weapon.id));
            let (mesh, material) = if let Some(previous) = previous {
                if previous.shape != shape
                    && let Some(mut mesh) = meshes.get_mut(&previous.mesh)
                {
                    *mesh = shape.mesh();
                }
                (previous.mesh.clone(), previous.material.clone())
            } else {
                (
                    meshes.add(shape.mesh()),
                    materials.add(glow(colors[index % colors.len()], 5.0)),
                )
            };
            WeaponVisual {
                id: weapon.id.clone(),
                mesh,
                material,
                shape,
            }
        })
        .collect();
    commands.insert_resource(WeaponVisuals(assets));
}

pub(super) fn attach_projectile_visuals(
    mut commands: Commands,
    assets: Res<WeaponVisuals>,
    projectiles: Query<(Entity, &WorldPosition, &Projectile, &Collider), Added<Projectile>>,
) {
    for (entity, position, projectile, collider) in &projectiles {
        let visual = &assets.0[projectile.weapon];
        let height = collider.radius + 7.0;
        commands.entity(entity).insert((
            Mesh3d(visual.mesh.clone()),
            MeshMaterial3d(visual.material.clone()),
            world_transform(position.0, height),
            WorldVisual::at_height(height),
            survivors_presentation::interpolation::InterpolatedVisual::default(),
            Visibility::Visible,
            NotShadowCaster,
        ));
    }
}

pub(super) fn attach_orbital_visuals(
    mut commands: Commands,
    assets: Res<WeaponVisuals>,
    orbitals: Query<(Entity, &WorldPosition, &OrbitingWeapon), Added<OrbitingWeapon>>,
) {
    for (entity, position, orbital) in &orbitals {
        let visual = &assets.0[orbital.weapon];
        commands.entity(entity).insert((
            Mesh3d(visual.mesh.clone()),
            MeshMaterial3d(visual.material.clone()),
            world_transform(position.0, 10.0),
            WorldVisual::at_height(10.0),
            Visibility::Visible,
            NotShadowCaster,
        ));
    }
}
