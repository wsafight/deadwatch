//! Budgeted transient 3D VFX meshes and dynamic flash point lights.

use bevy::{light::NotShadowCaster, prelude::*};

/// Shared primitive meshes for lightweight 3D combat VFX.
#[derive(Resource)]
pub struct VfxMeshes {
    pub ring: Handle<Mesh>,
    pub disc: Handle<Mesh>,
    pub pillar: Handle<Mesh>,
    pub orb: Handle<Mesh>,
    pub spike: Handle<Mesh>,
}

/// Hard upper bounds on concurrent transient VFX meshes and dynamic point lights.
#[derive(Resource, Debug, Clone, Copy)]
pub struct VfxBudget {
    pub max_vfx: usize,
    pub max_lights: usize,
}

impl Default for VfxBudget {
    fn default() -> Self {
        Self {
            max_vfx: 96,
            max_lights: 6,
        }
    }
}

#[derive(Component)]
pub struct TransientVfx {
    age: f32,
    lifetime: f32,
    start_scale: Vec3,
    end_scale: Vec3,
    spin: f32,
    rise: f32,
    base_alpha: f32,
    base_emissive: LinearRgba,
    material: Handle<StandardMaterial>,
}

#[derive(Component)]
pub struct TransientLight {
    age: f32,
    lifetime: f32,
    peak_intensity: f32,
}

pub struct VfxSpec {
    pub pos: Vec3,
    pub rot: Quat,
    pub start: Vec3,
    pub end: Vec3,
    pub life: f32,
    pub spin: f32,
    pub rise: f32,
    pub color: Color,
    pub emissive: LinearRgba,
}

pub fn setup_vfx_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(VfxMeshes {
        ring: meshes.add(Torus::new(0.84, 1.0)),
        disc: meshes.add(Cylinder::new(1.0, 0.08)),
        pillar: meshes.add(Cylinder::new(1.0, 1.0)),
        orb: meshes.add(Sphere::new(1.0)),
        spike: meshes.add(Cone::new(0.55, 1.0)),
    });
}

pub fn spawn_vfx(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    mesh: Handle<Mesh>,
    s: VfxSpec,
) {
    let base_alpha = s.color.alpha();
    let material = materials.add(StandardMaterial {
        base_color: s.color,
        emissive: s.emissive,
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(material.clone()),
        Transform::from_translation(s.pos)
            .with_rotation(s.rot)
            .with_scale(s.start),
        NotShadowCaster,
        TransientVfx {
            age: 0.0,
            lifetime: s.life.max(0.05),
            start_scale: s.start,
            end_scale: s.end,
            spin: s.spin,
            rise: s.rise,
            base_alpha,
            base_emissive: s.emissive,
            material,
        },
    ));
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_beam(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    pillar_mesh: Handle<Mesh>,
    from: Vec3,
    to: Vec3,
    width: f32,
    life: f32,
    color: Color,
    emissive: LinearRgba,
) {
    let delta = to - from;
    let length = delta.length();
    if length < 1.0 {
        return;
    }
    let mid = (from + to) * 0.5;
    let rot = Quat::from_rotation_arc(Vec3::Y, delta / length);
    spawn_vfx(
        commands,
        materials,
        pillar_mesh,
        VfxSpec {
            pos: mid,
            rot,
            start: Vec3::new(width, length, width),
            end: Vec3::new(width * 0.12, length, width * 0.12),
            life,
            spin: 0.0,
            rise: 0.0,
            color,
            emissive,
        },
    );
}

pub fn spawn_flash(
    commands: &mut Commands,
    pos: Vec3,
    color: Color,
    peak: f32,
    range: f32,
    life: f32,
) {
    commands.spawn((
        PointLight {
            color,
            intensity: peak,
            range,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(pos + Vec3::Y * 45.0),
        TransientLight {
            age: 0.0,
            lifetime: life.max(0.05),
            peak_intensity: peak,
        },
    ));
}

pub fn tick_transient_vfx(
    mut commands: Commands,
    time: Res<Time>,
    budget: Option<Res<VfxBudget>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut query: Query<(Entity, &mut TransientVfx, &mut Transform)>,
    mut active: Local<Vec<(f32, Entity)>>,
) {
    let dt = time.delta_secs();
    let max_vfx = budget.map_or(96, |b| b.max_vfx);
    active.clear();
    for (entity, mut vfx, mut transform) in &mut query {
        vfx.age += dt;
        if vfx.age >= vfx.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let t = (vfx.age / vfx.lifetime).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let fade = (1.0 - t).powi(2);
        transform.scale = vfx.start_scale.lerp(vfx.end_scale, ease);
        transform.translation.y += vfx.rise * dt;
        if vfx.spin != 0.0 {
            transform.rotate_y(vfx.spin * dt);
        }
        if let Some(mut mat) = materials.get_mut(&vfx.material) {
            mat.base_color.set_alpha(vfx.base_alpha * fade);
            mat.emissive = LinearRgba::rgb(
                vfx.base_emissive.red * fade,
                vfx.base_emissive.green * fade,
                vfx.base_emissive.blue * fade,
            );
        }
        active.push((vfx.lifetime - vfx.age, entity));
    }
    if active.len() > max_vfx {
        active.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let excess = active.len() - max_vfx;
        for &(_, entity) in active.iter().take(excess) {
            commands.entity(entity).despawn();
        }
    }
}

pub fn tick_transient_lights(
    mut commands: Commands,
    time: Res<Time>,
    budget: Option<Res<VfxBudget>>,
    mut query: Query<(Entity, &mut TransientLight, &mut PointLight)>,
    mut active: Local<Vec<(f32, Entity)>>,
) {
    let dt = time.delta_secs();
    let max_lights = budget.map_or(6, |b| b.max_lights);
    active.clear();
    for (entity, mut light, mut point) in &mut query {
        light.age += dt;
        if light.age >= light.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let t = (light.age / light.lifetime).clamp(0.0, 1.0);
        point.intensity = light.peak_intensity * (1.0 - t).powi(2);
        active.push((point.intensity, entity));
    }
    if active.len() > max_lights {
        active.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let excess = active.len() - max_lights;
        for &(_, entity) in active.iter().take(excess) {
            commands.entity(entity).despawn();
        }
    }
}
