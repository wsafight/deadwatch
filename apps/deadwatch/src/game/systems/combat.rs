mod weapons;

use bevy::prelude::*;
use survivors_core::{PreviousPosition, sweep_circles};

use crate::app_state::GameState;

use super::super::{
    Collider, DamageApplied, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, GameplayConfig,
    Health, Invulnerability, Player, RunStats, WorldPosition,
};

pub use survivors_gameplay::weapons::tick_orbital_hit_cooldowns;
pub use weapons::{
    forward_weapon_impacts, proc_weapon_evolutions, resolve_orbital_hits, resolve_projectile_hits,
};

#[allow(clippy::type_complexity)]
pub fn resolve_enemy_contact(
    config: Res<GameplayConfig>,
    spatial_index: Res<EnemySpatialIndex>,
    mut stats: ResMut<RunStats>,
    mut damage_messages: MessageWriter<DamageMessage>,
    mut players: Query<
        (
            Entity,
            &mut WorldPosition,
            &Collider,
            &Health,
            &mut Invulnerability,
            Option<&PreviousPosition>,
            Option<&crate::game::unique::UniqueState>,
        ),
        (With<Player>, Without<Enemy>),
    >,
    overdrive: Res<survivors_gameplay::skills::Overdrive>,
    enemies: Query<
        (
            &WorldPosition,
            &Collider,
            &Health,
            &Enemy,
            Option<&PreviousPosition>,
            Option<&crate::game::Boss>,
        ),
        Without<Player>,
    >,
) {
    let Ok((
        player_entity,
        mut player_position,
        player_collider,
        health,
        mut invulnerability,
        previous,
        unique,
    )) = players.single_mut()
    else {
        return;
    };
    if health.current <= 0.0 || invulnerability.remaining > 0.0 {
        return;
    }

    let start = previous.map_or(player_position.0, |p| p.0);
    let search_radius = player_collider.radius
        + config.max_enemy_radius()
        + spatial_index.max_travel
        + start.distance(player_position.0);
    for enemy_entity in spatial_index.nearby(player_position.0, search_radius) {
        let Ok((enemy_position, enemy_collider, enemy_health, enemy, enemy_previous, boss)) =
            enemies.get(enemy_entity)
        else {
            continue;
        };
        if enemy_health.current <= 0.0 {
            continue;
        }
        if sweep_circles(
            start,
            player_position.0,
            player_collider.radius,
            enemy_previous.map_or(enemy_position.0, |p| p.0),
            enemy_position.0,
            enemy_collider.radius,
        )
        .is_none()
        {
            continue;
        }

        stats.pending_hit = if boss.is_some() {
            "boss".into()
        } else {
            match enemy.kind {
                crate::game::EnemyKind::Walker => "walker",
                crate::game::EnemyKind::Brute => "brute",
                crate::game::EnemyKind::Hunter => "hunter",
                crate::game::EnemyKind::Ranged => "ranged",
                crate::game::EnemyKind::Exploder => "exploder",
            }
            .into()
        };
        damage_messages.write(DamageMessage {
            target: player_entity,
            amount: enemy.contact_damage,
            source: DamageSource::EnemyContact,
        });
        if unique.is_some_and(|state| state.reflect > 0.0) || overdrive.bulwark > 0.0 {
            damage_messages.write(DamageMessage {
                target: enemy_entity,
                amount: enemy.contact_damage * 0.45,
                source: DamageSource::Ability,
            });
        }
        invulnerability.remaining = config.player.contact_invulnerability;
        let knockback = (player_position.0 - enemy_position.0).normalize_or_zero() * 24.0;
        player_position.0 += knockback;
        break;
    }
}

pub fn resolve_enemy_bolts(
    mut commands: Commands,
    arena: Option<Res<crate::game::map::Arena>>,
    mut stats: ResMut<RunStats>,
    mut damage: MessageWriter<DamageMessage>,
    players: Query<(Entity, &WorldPosition, &Collider, &Health), With<Player>>,
    bolts: Query<(
        Entity,
        &WorldPosition,
        &Collider,
        &crate::game::EnemyBolt,
        Option<&PreviousPosition>,
    )>,
) {
    let player_hit = players
        .single()
        .ok()
        .filter(|(_, _, _, health)| health.current > 0.0);
    for (entity, bolt_pos, bolt_collider, bolt, previous) in &bolts {
        if let Some(arena) = arena.as_ref() {
            let start = previous.map_or(bolt_pos.0, |p| p.0);
            let out_of_bounds = bolt_pos.0.x.abs() > crate::game::map::ARENA_HALF
                || bolt_pos.0.y.abs() > crate::game::map::ARENA_HALF;
            if out_of_bounds
                || arena.obstacles().overlaps(bolt_pos.0, bolt_collider.radius)
                || arena
                    .obstacles()
                    .cast(start, bolt_pos.0, bolt_collider.radius)
                    .is_some()
            {
                commands.entity(entity).try_despawn();
                continue;
            }
        }
        let Some((player, position, collider, _)) = player_hit else {
            continue;
        };
        let reach = collider.radius + bolt_collider.radius;
        if position.0.distance_squared(bolt_pos.0) <= reach * reach {
            stats.pending_hit = "bolt".into();
            damage.write(DamageMessage {
                target: player,
                amount: bolt.damage,
                source: DamageSource::EnemyContact,
            });
            commands.entity(entity).try_despawn();
        }
    }
}

type ExploderPlayerQuery<'w, 's> =
    Query<'w, 's, (Entity, &'static WorldPosition, &'static Health), (With<Player>, Without<Enemy>)>;
type ExploderEnemyQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static WorldPosition,
        &'static Enemy,
        &'static mut Health,
        &'static crate::game::EnemyAction,
    ),
    (With<Enemy>, Without<Player>),
>;

pub fn resolve_exploder_bursts(
    mut stats: ResMut<RunStats>,
    mut damage: MessageWriter<DamageMessage>,
    mut skill_events: MessageWriter<crate::game::EnemySkillEvent>,
    players: ExploderPlayerQuery,
    mut enemies: ExploderEnemyQuery,
) {
    let Ok((player, player_pos, player_health)) = players.single() else {
        return;
    };
    if player_health.current <= 0.0 {
        return;
    }
    for (position, enemy, mut health, action) in &mut enemies {
        if !matches!(enemy.kind, crate::game::EnemyKind::Exploder)
            || health.current <= 0.0
            || action.phase != 1
            || action.timer < 0.8
        {
            continue;
        }
        skill_events.write(crate::game::EnemySkillEvent::ExploderDetonate {
            origin: position.0,
            radius: 96.0,
        });
        if position.0.distance_squared(player_pos.0) < 96.0 * 96.0 {
            stats.pending_hit = "exploder".into();
            damage.write(DamageMessage {
                target: player,
                amount: enemy.contact_damage * 2.4,
                source: DamageSource::EnemyContact,
            });
        }
        health.current = 0.0;
    }
}

pub fn record_damage_stats(
    mut damage_messages: MessageReader<DamageApplied>,
    mut stats: ResMut<RunStats>,
) {
    for damage in damage_messages.read() {
        match damage.source {
            DamageSource::Weapon { .. } => {
                stats.damage_dealt += damage.amount;
                stats.weapon_damage += damage.amount;
                stats.weapon_hits = stats.weapon_hits.saturating_add(1);
            }
            DamageSource::Skill { .. } => {
                stats.damage_dealt += damage.amount;
                stats.skill_damage += damage.amount;
            }
            DamageSource::Ability | DamageSource::Burning => stats.damage_dealt += damage.amount,
            DamageSource::EnemyContact => {
                stats.damage_taken += damage.amount;
                if !stats.pending_hit.is_empty() {
                    stats.death_source = stats.pending_hit.clone();
                } else if stats.death_source.is_empty() {
                    stats.death_source = "contact".into();
                }
            }
        }
    }
}

pub fn detect_game_over(
    players: Query<&Health, With<Player>>,
    director: Res<crate::game::WaveDirector>,
    mut stats: ResMut<RunStats>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let Ok(health) = players.single() else {
        return;
    };
    if health.current <= 0.0 {
        stats.death_wave = director.snapshot().wave;
        if stats.death_source.is_empty() {
            stats.death_source = if stats.pending_hit.is_empty() {
                "contact".into()
            } else {
                stats.pending_hit.clone()
            };
        }
        next_state.set(GameState::GameOver);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Projectile;
    use survivors_gameplay::weapons::WeaponImpact;

    #[test]
    fn enemy_bolts_despawn_when_hitting_arena_obstacles() {
        let mut app = App::new();
        app.init_resource::<crate::game::map::Arena>()
            .init_resource::<RunStats>()
            .add_message::<DamageMessage>()
            .add_systems(Update, resolve_enemy_bolts);

        let bolt = app
            .world_mut()
            .spawn((
                crate::game::EnemyBolt {
                    damage: 12.0,
                    kind: crate::game::EnemyBoltKind::ArcaneSpear,
                },
                Collider { radius: 7.0 },
                WorldPosition(Vec2::new(650.0, 0.0)),
            ))
            .id();

        app.update();
        assert!(app.world().get_entity(bolt).is_err());
    }

    #[test]
    fn projectiles_damage_enemies_but_never_the_player() {
        let mut app = App::new();
        app.init_resource::<GameplayConfig>()
            .init_resource::<EnemySpatialIndex>()
            .init_resource::<RunStats>()
            .add_message::<DamageMessage>()
            .add_message::<DamageApplied>()
            .add_message::<WeaponImpact>()
            .add_systems(
                Update,
                (
                    crate::game::systems::rebuild_enemy_spatial_index,
                    resolve_projectile_hits,
                    forward_weapon_impacts,
                    survivors_core::apply_damage::<DamageSource>,
                    record_damage_stats,
                )
                    .chain(),
            );

        let player = app
            .world_mut()
            .spawn((
                Player,
                Health::new(100.0),
                Collider { radius: 20.0 },
                WorldPosition::default(),
            ))
            .id();
        let enemy = app
            .world_mut()
            .spawn((
                Enemy {
                    speed: 0.0,
                    contact_damage: 0.0,
                    experience: 0,
                    kind: crate::game::EnemyKind::Walker,
                },
                Health::new(30.0),
                Collider { radius: 17.0 },
                WorldPosition::default(),
            ))
            .id();
        app.world_mut().spawn((
            Projectile {
                damage: 10.0,
                weapon: 0,
                pierce: 0,
            },
            Collider { radius: 5.0 },
            WorldPosition::default(),
        ));

        app.update();

        assert_eq!(app.world().get::<Health>(player).unwrap().current, 100.0);
        assert_eq!(app.world().get::<Health>(enemy).unwrap().current, 20.0);
    }

    #[test]
    fn damage_messages_are_applied_and_clamped() {
        let mut app = App::new();
        app.init_resource::<RunStats>()
            .add_message::<DamageMessage>()
            .add_message::<DamageApplied>()
            .add_systems(
                Update,
                (
                    survivors_core::apply_damage::<DamageSource>,
                    record_damage_stats,
                )
                    .chain(),
            );
        let target = app.world_mut().spawn(Health::new(12.0)).id();
        app.world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .write(DamageMessage {
                target,
                amount: 20.0,
                source: DamageSource::Weapon {
                    index: 0,
                    orbital: false,
                },
            });

        app.update();

        assert_eq!(app.world().get::<Health>(target).unwrap().current, 0.0);
        assert_eq!(app.world().resource::<RunStats>().damage_dealt, 12.0);
    }
}
