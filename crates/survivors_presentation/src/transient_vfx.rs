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

/// Slots of shared materials per quantized color, so concurrent VFX reuse a
/// bounded set of materials instead of allocating a unique one per spawn.
/// Instances colliding in one slot share fade state briefly; with 8 slots per
/// color and lifetimes under a second, collisions are rare and momentary.
const POOL_SLOTS: usize = 8;

#[derive(Default)]
struct MaterialSlots {
    materials: Vec<Handle<StandardMaterial>>,
    next: usize,
}

/// Round-robin pool of shared VFX materials keyed by quantized color+emissive.
#[derive(Resource, Default)]
pub struct VfxMaterialPool {
    slots: bevy::platform::collections::HashMap<u32, MaterialSlots>,
}

fn quantize4(value: f32) -> u32 {
    (value.clamp(0.0, 1.0) * 15.0).round() as u32
}

fn pool_key(color: Color, emissive: LinearRgba) -> u32 {
    let c = color.to_linear();
    let mut key = 0u32;
    for v in [c.red, c.green, c.blue, c.alpha] {
        key = (key << 4) | quantize4(v);
    }
    for v in [
        (emissive.red / 16.0).clamp(0.0, 1.0),
        (emissive.green / 16.0).clamp(0.0, 1.0),
        (emissive.blue / 16.0).clamp(0.0, 1.0),
    ] {
        key = (key << 4) | quantize4(v);
    }
    key
}

impl VfxMaterialPool {
    pub fn material(
        &mut self,
        assets: &mut Assets<StandardMaterial>,
        color: Color,
        emissive: LinearRgba,
    ) -> Handle<StandardMaterial> {
        let entry = self.slots.entry(pool_key(color, emissive)).or_default();
        if entry.materials.len() < POOL_SLOTS {
            entry.materials.push(assets.add(StandardMaterial {
                base_color: color,
                emissive,
                unlit: true,
                alpha_mode: AlphaMode::Add,
                double_sided: true,
                cull_mode: None,
                ..default()
            }));
        }
        let index = entry.next % entry.materials.len();
        entry.next = entry.next.wrapping_add(1);
        entry.materials[index].clone()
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
    pool: &mut VfxMaterialPool,
    materials: &mut Assets<StandardMaterial>,
    mesh: Handle<Mesh>,
    s: VfxSpec,
) {
    let base_alpha = s.color.alpha();
    let material = pool.material(materials, s.color, s.emissive);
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
    pool: &mut VfxMaterialPool,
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
        pool,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> Assets<StandardMaterial> {
        Assets::default()
    }

    #[test]
    fn same_color_spawns_share_a_bounded_material_pool() {
        let mut pool = VfxMaterialPool::default();
        let mut assets = assets();
        let color = Color::srgba(1.0, 0.45, 0.25, 0.9);
        let emissive = LinearRgba::rgb(7.5, 3.0, 0.9);
        let mut handles = Vec::new();
        for _ in 0..64 {
            handles.push(pool.material(&mut assets, color, emissive));
        }
        assert_eq!(assets.len(), POOL_SLOTS);
        let first = handles[0].clone();
        assert_eq!(handles[POOL_SLOTS], first, "round-robin wraps");
    }

    #[test]
    fn distinct_colors_get_distinct_materials() {
        let mut pool = VfxMaterialPool::default();
        let mut assets = assets();
        let a = pool.material(
            &mut assets,
            Color::srgba(1.0, 0.0, 0.0, 1.0),
            LinearRgba::rgb(4.0, 0.0, 0.0),
        );
        let b = pool.material(
            &mut assets,
            Color::srgba(0.0, 1.0, 0.0, 1.0),
            LinearRgba::rgb(0.0, 4.0, 0.0),
        );
        assert_ne!(a, b);
    }

    #[test]
    fn nearly_identical_colors_share_the_same_bounded_pool() {
        let mut pool = VfxMaterialPool::default();
        let mut assets = assets();
        let emissive = LinearRgba::rgb(7.5, 3.0, 0.9);
        // Alternate two sub-quantum color variants: they must draw from one
        // shared slot ring, so total materials stay bounded at POOL_SLOTS.
        for i in 0..POOL_SLOTS * 3 {
            let green = if i % 2 == 0 { 0.450 } else { 0.452 };
            pool.material(&mut assets, Color::srgba(1.0, green, 0.25, 0.9), emissive);
        }
        assert_eq!(assets.len(), POOL_SLOTS);
    }
}
