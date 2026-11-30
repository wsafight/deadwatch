use std::f32::consts::TAU;

use bevy::prelude::*;

use super::super::{
    Arsenal, Collider, Facing, OrbitingWeapon, Player, PlayerBuild, RunEntity, WeaponBehavior,
    WeaponCatalog, WorldPosition,
};

pub fn sync_orbiting_weapons(
    mut commands: Commands,
    catalog: Res<WeaponCatalog>,
    arsenal: Res<Arsenal>,
    build: Res<PlayerBuild>,
    players: Query<&WorldPosition, With<Player>>,
    mut orbitals: Query<(Entity, &mut OrbitingWeapon, &mut Collider)>,
    mut synced_levels: Local<Vec<u32>>,
) {
    if !catalog.is_changed()
        && !build.is_changed()
        && synced_levels.len() == catalog.weapons.len()
        && catalog
            .weapons
            .iter()
            .zip(synced_levels.iter())
            .all(|(weapon, level)| arsenal.level(weapon) == *level)
    {
        return;
    }
    let Ok(player_position) = players.single() else {
        return;
    };
    synced_levels.clear();
    synced_levels.extend(catalog.weapons.iter().map(|weapon| arsenal.level(weapon)));

    for (entity, orbital, _) in &orbitals {
        let definition = &catalog.weapons[orbital.weapon];
        let level = arsenal.level(definition);
        if level == 0
            || orbital.slot
                >= super::super::evolution::effective_level(definition, level, &build).count
        {
            commands.entity(entity).despawn();
        }
    }
    for slot in arsenal.0.entries() {
        let Some((weapon, definition)) = catalog.find(slot.id()) else {
            continue;
        };
        let WeaponBehavior::Orbital(orbital) = &definition.behavior else {
            continue;
        };
        let level = super::super::evolution::effective_level(definition, slot.level(), &build);
        for blade in 0..level.count {
            let mut updated = OrbitingWeapon {
                weapon,
                slot: blade,
                count: level.count,
                angle: 0.0,
                angular_speed: orbital.angular_speed,
                orbit_radius: orbital.orbit_radius
                    + crate::game::evolution::evolved(definition, slot.level(), &build)
                        .map_or(0.0, |e| e.orbit_radius_bonus),
                damage: level.damage,
                hit_cooldown: level.cooldown,
            };
            if let Some((_, mut existing, mut collider)) = orbitals
                .iter_mut()
                .find(|(_, existing, _)| existing.weapon == weapon && existing.slot == blade)
            {
                updated.angle = existing.angle;
                *existing = updated;
                collider.radius = orbital.radius;
            } else {
                // Keep new blades on the same phase as their existing siblings.
                updated.angle = orbitals
                    .iter()
                    .find(|(_, existing, _)| existing.weapon == weapon)
                    .map_or(0.0, |(_, existing, _)| existing.angle);
                let angle = updated.angle + blade as f32 * TAU / level.count as f32;
                commands.spawn((
                    updated,
                    RunEntity,
                    Collider {
                        radius: orbital.radius,
                    },
                    WorldPosition(
                        player_position.0 + Vec2::from_angle(angle) * orbital.orbit_radius,
                    ),
                    Facing(Vec2::from_angle(angle)),
                ));
            }
        }
    }
}

pub fn spin_axe(
    stats: Res<super::super::RunStats>,
    catalog: Res<WeaponCatalog>,
    arsenal: Res<Arsenal>,
    build: Res<PlayerBuild>,
    players: Query<&crate::game::unique::UniqueState, With<Player>>,
    mut orbitals: Query<&mut OrbitingWeapon>,
) {
    let (spinning, surging) = players
        .single()
        .ok()
        .map_or((false, false), |state| {
            (state.axe_spin > 0.0, state.weapon_surge > 0.0)
        });
    let breath = (stats.elapsed * 2.5).sin() * 0.5 + 0.5;
    for mut orbital in &mut orbitals {
        let Some(weapon) = catalog.weapons.get(orbital.weapon) else {
            continue;
        };
        if weapon.id.as_str() == "axe" {
            orbital.angular_speed = if spinning { TAU / 1.25 } else { 0.0 };
        } else if weapon.id.as_str() == "blades" {
            let WeaponBehavior::Orbital(def) = &weapon.behavior else {
                continue;
            };
            orbital.angular_speed = if surging {
                def.angular_speed * 1.75
            } else {
                def.angular_speed
            };
            if orbital.count >= 3 || surging {
                let level = arsenal.level(weapon);
                let evo_bonus = crate::game::evolution::evolved(weapon, level, &build)
                    .map_or(0.0, |e| e.orbit_radius_bonus);
                let base = def.orbit_radius + evo_bonus;
                let surge_mul = if surging { 1.22 } else { 1.0 };
                orbital.orbit_radius = base * (0.86 + breath * 0.62) * surge_mul;
            }
        }
    }
}

pub use survivors_gameplay::weapons::move_orbiting_weapons;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbital_entities_follow_the_build_count() {
        let mut app = App::new();
        app.init_resource::<WeaponCatalog>()
            .init_resource::<Arsenal>()
            .init_resource::<PlayerBuild>()
            .add_systems(Update, sync_orbiting_weapons);
        app.world_mut().spawn((Player, WorldPosition::default()));
        app.update();
        assert_eq!(orbital_count(&mut app), 1);
        for _ in 0..2 {
            app.world_mut()
                .resource_mut::<Arsenal>()
                .0
                .equip_or_upgrade("blades".into(), 4)
                .unwrap();
        }
        app.update();
        assert_eq!(orbital_count(&mut app), 3);
    }

    fn orbital_count(app: &mut App) -> usize {
        let world = app.world_mut();
        let mut query = world.query::<&OrbitingWeapon>();
        query.iter(world).count()
    }
}
