use std::f32::consts::{FRAC_PI_2, PI};

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use survivors_presentation::{
    WorldVisual, facing_rotation, logical_to_world,
    particles::{BurstStyle, EffectPriority, ParticleBurst, ParticleRequest},
    world_transform,
};

use super::glow;
use crate::{
    app_state::GameState,
    game::{
        Collider, OrbitingWeapon, Projectile, Velocity, WeaponBehavior, WeaponCatalog,
        WeaponDefinition, WorldPosition,
    },
};

#[derive(Resource)]
pub(super) struct WeaponVisuals(Vec<WeaponVisual>);

struct WeaponVisual {
    primary_mesh: Handle<Mesh>,
    accent_mesh: Handle<Mesh>,
    core_mesh: Handle<Mesh>,
    primary_mat: Handle<StandardMaterial>,
    accent_mat: Handle<StandardMaterial>,
    core_mat: Handle<StandardMaterial>,
    trail_color: Color,
    trail_end: Color,
    shape: WeaponShape,
}

#[derive(Clone, Copy, PartialEq)]
enum WeaponShape {
    Bolt(f32),
    Pellet(f32),
    Blade(f32),
    Slash(f32),
    Axe(f32),
    NovaRing(f32),
}

impl WeaponShape {
    fn from_weapon(weapon: &WeaponDefinition) -> Self {
        match (weapon.id.as_str(), &weapon.behavior) {
            ("pistol", WeaponBehavior::Projectile(d)) => Self::Bolt(d.radius),
            ("scattergun", WeaponBehavior::Projectile(d)) => Self::Pellet(d.radius),
            ("sword", WeaponBehavior::Projectile(d)) => Self::Slash(d.radius),
            ("nova", WeaponBehavior::Projectile(d)) => Self::NovaRing(d.radius),
            ("axe", WeaponBehavior::Orbital(d)) => Self::Axe(d.radius),
            (_, WeaponBehavior::Projectile(d)) => Self::Bolt(d.radius),
            (_, WeaponBehavior::Orbital(d)) => Self::Blade(d.radius),
        }
    }

    fn palette(self) -> (Color, Color, Color, Color) {
        match self {
            Self::Bolt(_) => (
                Color::srgb(1.0, 0.84, 0.24),
                Color::srgb(1.0, 0.96, 0.72),
                Color::srgb(1.0, 0.82, 0.28),
                Color::srgba(1.0, 0.38, 0.08, 0.0),
            ),
            Self::Pellet(_) => (
                Color::srgb(1.0, 0.44, 0.14),
                Color::srgb(1.0, 0.88, 0.42),
                Color::srgb(1.0, 0.56, 0.18),
                Color::srgba(0.92, 0.12, 0.04, 0.0),
            ),
            Self::Blade(_) => (
                Color::srgb(0.32, 0.94, 1.0),
                Color::srgb(0.84, 0.98, 1.0),
                Color::srgb(0.45, 0.96, 1.0),
                Color::srgba(0.12, 0.42, 1.0, 0.0),
            ),
            Self::Slash(_) => (
                Color::srgb(0.92, 0.95, 1.0),
                Color::srgb(0.76, 0.52, 1.0),
                Color::srgb(0.88, 0.94, 1.0),
                Color::srgba(0.55, 0.25, 1.0, 0.0),
            ),
            Self::Axe(_) => (
                Color::srgb(1.0, 0.26, 0.18),
                Color::srgb(1.0, 0.78, 0.26),
                Color::srgb(1.0, 0.42, 0.16),
                Color::srgba(0.75, 0.08, 0.04, 0.0),
            ),
            Self::NovaRing(_) => (
                Color::srgb(0.32, 1.0, 0.78),
                Color::srgb(0.82, 1.0, 0.94),
                Color::srgb(0.36, 1.0, 0.80),
                Color::srgba(0.10, 0.55, 0.95, 0.0),
            ),
        }
    }

    fn build_meshes(self, meshes: &mut Assets<Mesh>) -> (Handle<Mesh>, Handle<Mesh>, Handle<Mesh>) {
        match self {
            Self::Bolt(r) => (
                meshes.add(Cone::new(r * 0.85, r * 4.4)),
                meshes.add(Cylinder::new(r * 0.42, r * 3.6)),
                meshes.add(Sphere::new(r * 0.72)),
            ),
            Self::Pellet(r) => (
                meshes.add(Sphere::new(r * 1.25)),
                meshes.add(Torus::new(r * 0.75, r * 1.15)),
                meshes.add(Sphere::new(r * 0.72)),
            ),
            Self::Blade(r) => (
                // Swept twin-crescent chakram blade + outer energy ring + hot gem core
                meshes.add(crescent_arc_mesh(r * 0.85, r * 2.15, 2.6, 14, PI * 1.15)),
                meshes.add(Torus::new(r * 1.32, r * 1.68)),
                meshes.add(Sphere::new(r * 0.72)),
            ),
            Self::Slash(r) => (
                // Wide curved crescent sword-qi wave + inner bright edge + energy flare
                meshes.add(crescent_arc_mesh(r * 1.25, r * 2.85, 3.2, 16, PI * 0.92)),
                meshes.add(crescent_arc_mesh(r * 1.75, r * 2.55, 4.4, 14, PI * 0.82)),
                meshes.add(Sphere::new(r * 0.65)),
            ),
            Self::Axe(r) => (
                // Twin curved battleaxe crescent blades + metal haft + fiery core
                meshes.add(crescent_arc_mesh(r * 0.75, r * 2.15, 4.0, 12, PI * 0.78)),
                meshes.add(Cylinder::new(r * 0.24, r * 3.6)),
                meshes.add(Sphere::new(r * 0.65)),
            ),
            Self::NovaRing(r) => (
                meshes.add(Torus::new(r * 0.76, r * 1.28)),
                meshes.add(Torus::new(r * 0.36, r * 0.64)),
                meshes.add(Sphere::new(r * 0.55)),
            ),
        }
    }
}

/// Procedural 3D curved crescent blade mesh in the XZ plane (pointing along -Z).
fn crescent_arc_mesh(
    inner_r: f32,
    outer_r: f32,
    thickness: f32,
    segments: usize,
    arc_span: f32,
) -> Mesh {
    let segs = segments.max(4);
    let half_t = thickness * 0.5;
    let mut positions = Vec::with_capacity((segs + 1) * 4);
    let mut normals = Vec::with_capacity((segs + 1) * 4);
    let mut uvs = Vec::with_capacity((segs + 1) * 4);
    let mut indices = Vec::with_capacity(segs * 12);

    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let angle = -arc_span * 0.5 + u * arc_span;
        // Taper thickness & radial width toward both tips so it forms a razor crescent
        let taper = (u * PI).sin().powf(0.65);
        let r_mid = (inner_r + outer_r) * 0.5;
        let half_w = (outer_r - inner_r) * 0.5 * taper.max(0.06);
        let ri = r_mid - half_w;
        let ro = r_mid + half_w;
        let y = half_t * taper.max(0.15);
        let (s, c) = angle.sin_cos();
        // Oriented forward along -Z
        let ix = s * ri;
        let iz = -c * ri + inner_r * 0.45;
        let ox = s * ro;
        let oz = -c * ro + inner_r * 0.45;

        // Top inner, top outer, bottom inner, bottom outer
        positions.push([ix, y, iz]);
        positions.push([ox, y * 0.35, oz]);
        positions.push([ix, -y, iz]);
        positions.push([ox, -y * 0.35, oz]);

        normals.push([0.0, 1.0, 0.0]);
        normals.push([0.0, 1.0, 0.0]);
        normals.push([0.0, -1.0, 0.0]);
        normals.push([0.0, -1.0, 0.0]);

        uvs.push([u, 0.0]);
        uvs.push([u, 1.0]);
        uvs.push([u, 0.0]);
        uvs.push([u, 1.0]);
    }

    for i in 0..segs {
        let a = (i * 4) as u32;
        let b = ((i + 1) * 4) as u32;
        // Top face
        indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
        // Bottom face
        indices.extend_from_slice(&[a + 2, b + 3, a + 3, a + 2, b + 2, b + 3]);
    }

    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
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
    let assets = catalog
        .weapons
        .iter()
        .map(|weapon| {
            let shape = WeaponShape::from_weapon(weapon);
            let (primary_col, accent_col, trail_color, trail_end) = shape.palette();
            let (primary_mesh, accent_mesh, core_mesh) = shape.build_meshes(&mut meshes);
            let primary_mat = materials.add(glow(primary_col, 9.5));
            let accent_mat = materials.add(StandardMaterial {
                base_color: accent_col.with_alpha(0.75),
                emissive: LinearRgba::from(accent_col) * 11.0,
                unlit: true,
                alpha_mode: AlphaMode::Add,
                double_sided: true,
                cull_mode: None,
                ..default()
            });
            let core_mat = materials.add(glow(Color::WHITE, 14.0));
            WeaponVisual {
                primary_mesh,
                accent_mesh,
                core_mesh,
                primary_mat,
                accent_mat,
                core_mat,
                trail_color,
                trail_end,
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
        let Some(visual) = assets.0.get(projectile.weapon) else {
            continue;
        };
        let height = collider.radius + 11.0;
        let mut cmd = commands.entity(entity);
        cmd.insert((
            world_transform(position.0, height),
            WorldVisual::at_height(height),
            survivors_presentation::interpolation::InterpolatedVisual::default(),
            Visibility::Visible,
        ));
        match visual.shape {
            WeaponShape::Bolt(_) => {
                cmd.with_child((
                    Mesh3d(visual.primary_mesh.clone()),
                    MeshMaterial3d(visual.primary_mat.clone()),
                    Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.accent_mesh.clone()),
                    MeshMaterial3d(visual.accent_mat.clone()),
                    Transform::from_xyz(0.0, 0.0, 10.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.core_mesh.clone()),
                    MeshMaterial3d(visual.core_mat.clone()),
                    NotShadowCaster,
                ));
            }
            WeaponShape::Slash(_) => {
                cmd.with_child((
                    Mesh3d(visual.primary_mesh.clone()),
                    MeshMaterial3d(visual.primary_mat.clone()),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.accent_mesh.clone()),
                    MeshMaterial3d(visual.accent_mat.clone()),
                    Transform::from_xyz(0.0, 2.0, -4.0),
                    NotShadowCaster,
                ));
            }
            WeaponShape::NovaRing(_) | WeaponShape::Pellet(_) => {
                cmd.with_child((
                    Mesh3d(visual.primary_mesh.clone()),
                    MeshMaterial3d(visual.primary_mat.clone()),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.accent_mesh.clone()),
                    MeshMaterial3d(visual.accent_mat.clone()),
                    Transform::from_rotation(Quat::from_rotation_x(0.45)),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.core_mesh.clone()),
                    MeshMaterial3d(visual.core_mat.clone()),
                    NotShadowCaster,
                ));
            }
            _ => {
                cmd.with_child((
                    Mesh3d(visual.primary_mesh.clone()),
                    MeshMaterial3d(visual.primary_mat.clone()),
                    NotShadowCaster,
                ));
            }
        }
    }
}

pub(super) fn attach_orbital_visuals(
    mut commands: Commands,
    assets: Res<WeaponVisuals>,
    orbitals: Query<(Entity, &WorldPosition, &OrbitingWeapon), Added<OrbitingWeapon>>,
) {
    for (entity, position, orbital) in &orbitals {
        let Some(visual) = assets.0.get(orbital.weapon) else {
            continue;
        };
        let mut cmd = commands.entity(entity);
        cmd.insert((
            world_transform(position.0, 16.0),
            WorldVisual::at_height(16.0),
            Visibility::Visible,
        ));
        match visual.shape {
            WeaponShape::Blade(_) => {
                // Twin opposed crescent razor blades + glowing outer chakram ring + white-hot core
                cmd.with_child((
                    Mesh3d(visual.primary_mesh.clone()),
                    MeshMaterial3d(visual.primary_mat.clone()),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.primary_mesh.clone()),
                    MeshMaterial3d(visual.primary_mat.clone()),
                    Transform::from_rotation(Quat::from_rotation_y(PI)),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.accent_mesh.clone()),
                    MeshMaterial3d(visual.accent_mat.clone()),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.core_mesh.clone()),
                    MeshMaterial3d(visual.core_mat.clone()),
                    NotShadowCaster,
                ));
            }
            WeaponShape::Axe(_) => {
                // Double-headed glowing crimson-gold battleaxe
                cmd.with_child((
                    Mesh3d(visual.primary_mesh.clone()),
                    MeshMaterial3d(visual.primary_mat.clone()),
                    Transform::from_xyz(0.0, 0.0, -4.0),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.primary_mesh.clone()),
                    MeshMaterial3d(visual.primary_mat.clone()),
                    Transform::from_xyz(0.0, 0.0, 4.0)
                        .with_rotation(Quat::from_rotation_y(PI)),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.accent_mesh.clone()),
                    MeshMaterial3d(visual.accent_mat.clone()),
                    Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                    NotShadowCaster,
                ))
                .with_child((
                    Mesh3d(visual.core_mesh.clone()),
                    MeshMaterial3d(visual.core_mat.clone()),
                    NotShadowCaster,
                ));
            }
            _ => {
                cmd.with_child((
                    Mesh3d(visual.primary_mesh.clone()),
                    MeshMaterial3d(visual.primary_mat.clone()),
                    NotShadowCaster,
                ));
            }
        }
    }
}

#[allow(clippy::type_complexity)]
pub(super) fn orient_weapon_visuals(
    time: Res<Time>,
    mut projectiles: Query<(&Velocity, &mut Transform), (With<Projectile>, Without<OrbitingWeapon>)>,
    mut orbitals: Query<&mut Transform, With<OrbitingWeapon>>,
) {
    let dt = time.delta_secs();
    for (velocity, mut transform) in &mut projectiles {
        if velocity.0.length_squared() > 1.0 {
            transform.rotation = facing_rotation(velocity.0.normalize());
        }
    }
    for mut transform in &mut orbitals {
        transform.rotate_y(14.5 * dt);
    }
}

pub(super) fn emit_weapon_trails(
    time: Res<Time>,
    state: Res<State<GameState>>,
    assets: Option<Res<WeaponVisuals>>,
    orbitals: Query<(&WorldPosition, &OrbitingWeapon)>,
    projectiles: Query<(&WorldPosition, &Projectile)>,
    mut particles: MessageWriter<ParticleRequest>,
    mut timer: Local<f32>,
) {
    *timer -= time.delta_secs();
    if *state.get() != GameState::Playing || *timer > 0.0 {
        return;
    }
    *timer = 0.045;
    let Some(assets) = assets else {
        return;
    };

    for (pos, orbital) in orbitals.iter().take(12) {
        let Some(v) = assets.0.get(orbital.weapon) else {
            continue;
        };
        particles.write(ParticleRequest::Burst(
            ParticleBurst::at(
                logical_to_world(pos.0, 16.0),
                BurstStyle {
                    count: 5,
                    radius: 10.0,
                    lifetime: Vec2::new(0.14, 0.30),
                    speed: Vec2::new(15.0, 55.0),
                    lift: Vec2::new(4.0, 24.0),
                    gravity: 0.0,
                    stretch: 3.4,
                    size: Vec2::new(5.0, 10.0),
                    color: v.trail_color,
                    end_color: v.trail_end,
                    ..default()
                },
            )
            .with_priority(EffectPriority::Combat),
        ));
    }

    for (pos, proj) in projectiles.iter().take(14) {
        let Some(v) = assets.0.get(proj.weapon) else {
            continue;
        };
        let is_big = matches!(v.shape, WeaponShape::Slash(_) | WeaponShape::NovaRing(_));
        particles.write(ParticleRequest::Burst(
            ParticleBurst::at(
                logical_to_world(pos.0, 16.0),
                BurstStyle {
                    count: if is_big { 6 } else { 3 },
                    radius: if is_big { 16.0 } else { 6.0 },
                    lifetime: Vec2::new(0.12, 0.26),
                    speed: Vec2::new(12.0, 48.0),
                    lift: Vec2::new(2.0, 20.0),
                    gravity: 0.0,
                    stretch: 3.0,
                    size: if is_big { Vec2::new(5.5, 11.0) } else { Vec2::new(3.5, 7.0) },
                    color: v.trail_color,
                    end_color: v.trail_end,
                    ..default()
                },
            )
            .with_priority(EffectPriority::Ambient),
        ));
    }
}
