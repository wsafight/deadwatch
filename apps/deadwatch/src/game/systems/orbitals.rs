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
        let Some(definition) = catalog.weapons.get(orbital.weapon) else {
            // A hot-reloaded or replaced catalog can shrink below live indices.
            commands.entity(entity).despawn();
            continue;
        };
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

/// Curves thrown `"axe"` projectiles into a heavy boomerang arc that decelerates
/// outbound and whips back toward the player through enemy crowds.
pub fn boomerang_axes(
    time: Res<Time<Fixed>>,
    catalog: Res<WeaponCatalog>,
    players: Query<&WorldPosition, With<Player>>,
    mut axes: Query<
        (
            &super::super::Projectile,
            &super::super::Lifetime,
            &WorldPosition,
            &mut super::super::Velocity,
        ),
        Without<Player>,
    >,
) {
    let Ok(player_pos) = players.single() else {
        return;
    };
    let dt = time.delta_secs();
    for (proj, life, pos, mut vel) in &mut axes {
        let Some(def) = catalog.weapons.get(proj.weapon) else {
            continue;
        };
        if def.id.as_str() != "axe" {
            continue;
        }
        let WeaponBehavior::Projectile(p) = &def.behavior else {
            continue;
        };
        // First ~45% of flight: outbound decelerating slightly; remaining ~55%: whip back to player
        if life.remaining > p.lifetime * 0.56 {
            vel.0 *= (1.0 - 1.35 * dt).max(0.2);
        } else {
            let to_player = (player_pos.0 - pos.0).normalize_or_zero();
            let desired = to_player * (p.speed * 1.25);
            vel.0 = vel.0.lerp(desired, (dt * 7.5).min(1.0));
        }
    }
}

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

    #[test]
    fn stale_orbitals_with_out_of_range_weapon_indices_are_despawned() {
        let mut app = App::new();
        app.init_resource::<WeaponCatalog>()
            .init_resource::<Arsenal>()
            .init_resource::<PlayerBuild>()
            .add_systems(Update, sync_orbiting_weapons);
        app.world_mut().spawn((Player, WorldPosition::default()));
        // Simulates a catalog shrink under a live orbital (hot reload edge case).
        let stale = app
            .world_mut()
            .spawn((
                OrbitingWeapon {
                    weapon: usize::MAX,
                    slot: 0,
                    count: 1,
                    angle: 0.0,
                    angular_speed: 1.0,
                    orbit_radius: 10.0,
                    damage: 1.0,
                    hit_cooldown: 1.0,
                },
                Collider { radius: 4.0 },
                WorldPosition::default(),
            ))
            .id();
        app.update();
        assert!(
            app.world().get_entity(stale).is_err(),
            "orphaned orbital must be despawned, not crash the sync"
        );
    }

    #[test]
    fn spin_axe_only_rotates_while_the_spin_is_active() {
        use crate::game::unique::UniqueState;
        let mut app = App::new();
        app.init_resource::<WeaponCatalog>()
            .init_resource::<Arsenal>()
            .init_resource::<PlayerBuild>()
            .init_resource::<crate::game::RunStats>()
            .add_systems(Update, spin_axe);
        let catalog = app.world().resource::<WeaponCatalog>();
        let Some(axe) = catalog.weapons.iter().position(|w| w.id.as_str() == "axe") else {
            return; // no axe in this catalog: nothing to assert
        };
        app.world_mut()
            .spawn((Player, UniqueState::default()));
        let orbital = app
            .world_mut()
            .spawn(OrbitingWeapon {
                weapon: axe,
                slot: 0,
                count: 1,
                angle: 0.0,
                angular_speed: 1.0,
                orbit_radius: 10.0,
                damage: 1.0,
                hit_cooldown: 1.0,
            })
            .id();
        app.update();
        assert_eq!(
            app.world().get::<OrbitingWeapon>(orbital).unwrap().angular_speed,
            0.0,
            "the axe is idle without a dodge spin"
        );
        app.world_mut()
            .query_filtered::<&mut UniqueState, With<Player>>()
            .single_mut(app.world_mut())
            .unwrap()
            .axe_spin = 1.0;
        app.update();
        assert!(
            app.world().get::<OrbitingWeapon>(orbital).unwrap().angular_speed > 1.0,
            "the axe spins during the dodge window"
        );
    }
}
