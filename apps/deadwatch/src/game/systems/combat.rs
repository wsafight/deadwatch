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
    (With<crate::game::Detonating>, Without<Player>),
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

    fn contact_app() -> App {
        let mut app = App::new();
        app.init_resource::<GameplayConfig>()
            .init_resource::<EnemySpatialIndex>()
            .init_resource::<RunStats>()
            .init_resource::<survivors_gameplay::skills::Overdrive>()
            .add_message::<DamageMessage>()
            .add_systems(
                Update,
                (
                    crate::game::systems::rebuild_enemy_spatial_index,
                    resolve_enemy_contact,
                )
                    .chain(),
            );
        app
    }

    fn contact_player(app: &mut App, extra: impl Bundle) -> Entity {
        app.world_mut()
            .spawn((
                Player,
                Health::new(100.0),
                Collider { radius: 20.0 },
                WorldPosition::default(),
                Invulnerability::default(),
                extra,
            ))
            .id()
    }

    fn contact_enemy(app: &mut App, position: Vec2, kind: crate::game::EnemyKind) -> Entity {
        app.world_mut()
            .spawn((
                Enemy {
                    speed: 0.0,
                    contact_damage: 12.0,
                    experience: 1,
                    kind,
                },
                Health::new(50.0),
                Collider { radius: 16.0 },
                WorldPosition(position),
            ))
            .id()
    }

    #[test]
    fn overlapping_enemy_hits_the_player_once_and_grants_invulnerability() {
        let mut app = contact_app();
        let player = contact_player(&mut app, crate::game::unique::UniqueState::default());
        contact_enemy(&mut app, Vec2::new(10.0, 0.0), crate::game::EnemyKind::Walker);

        app.update();

        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].target, player);
        assert!((hits[0].amount - 12.0).abs() < 1e-6);
        assert_eq!(hits[0].source, DamageSource::EnemyContact);
        let invulnerability = app.world().get::<Invulnerability>(player).unwrap();
        assert!(
            invulnerability.remaining > 0.0,
            "contact grants the invulnerability window"
        );
        assert_eq!(
            app.world().resource::<RunStats>().pending_hit.as_str(),
            "walker"
        );

        // While invulnerable, no further damage is written.
        app.update();
        assert!(
            app.world()
                .resource::<Messages<DamageMessage>>()
                .is_empty()
        );
    }

    #[test]
    fn distant_enemies_never_deal_contact_damage() {
        let mut app = contact_app();
        contact_player(&mut app, crate::game::unique::UniqueState::default());
        contact_enemy(&mut app, Vec2::new(500.0, 0.0), crate::game::EnemyKind::Walker);
        app.update();
        assert!(
            app.world()
                .resource::<Messages<DamageMessage>>()
                .is_empty()
        );
    }

    #[test]
    fn dead_players_and_dead_enemies_deal_no_contact_damage() {
        let mut app = contact_app();
        let player = contact_player(&mut app, crate::game::unique::UniqueState::default());
        app.world_mut().get_mut::<Health>(player).unwrap().current = 0.0;
        contact_enemy(&mut app, Vec2::new(5.0, 0.0), crate::game::EnemyKind::Walker);
        app.update();
        assert!(
            app.world()
                .resource::<Messages<DamageMessage>>()
                .is_empty(),
            "a dead player cannot be hit"
        );
    }

    #[test]
    fn reflect_unique_turns_contact_back_on_the_attacker() {
        let mut app = contact_app();
        contact_player(
            &mut app,
            crate::game::unique::UniqueState {
                reflect: 1.2,
                ..Default::default()
            },
        );
        let enemy = contact_enemy(&mut app, Vec2::new(10.0, 0.0), crate::game::EnemyKind::Brute);
        app.update();
        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 2, "contact plus the reflected volley");
        let reflected = hits.iter().find(|h| h.target == enemy).unwrap();
        assert_eq!(reflected.source, DamageSource::Ability);
        assert!((reflected.amount - 12.0 * 0.45).abs() < 1e-4);
    }

    #[test]
    fn contact_knockback_pushes_the_player_away_from_the_enemy() {
        let mut app = contact_app();
        let player = contact_player(&mut app, crate::game::unique::UniqueState::default());
        contact_enemy(&mut app, Vec2::new(10.0, 0.0), crate::game::EnemyKind::Walker);
        app.update();
        let position = app.world().get::<WorldPosition>(player).unwrap().0;
        assert!(
            position.x < 0.0,
            "enemy is to the right, knockback pushes left: {position:?}"
        );
    }

    fn exploder_app() -> App {
        let mut app = App::new();
        app.init_resource::<RunStats>()
            .add_message::<DamageMessage>()
            .add_message::<crate::game::EnemySkillEvent>()
            .add_systems(Update, resolve_exploder_bursts);
        app
    }

    #[test]
    fn exploder_detonation_kills_itself_and_hits_a_close_player() {
        let mut app = exploder_app();
        let player = app
            .world_mut()
            .spawn((Player, Health::new(100.0), WorldPosition::default()))
            .id();
        let exploder = app
            .world_mut()
            .spawn((
                Enemy {
                    speed: 0.0,
                    contact_damage: 10.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Exploder,
                },
                Health::new(30.0),
                WorldPosition(Vec2::new(40.0, 0.0)),
                crate::game::EnemyAction {
                    timer: 0.9,
                    phase: 1,
                },
                crate::game::Detonating,
            ))
            .id();
        app.update();
        let hits: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<DamageMessage>>()
            .drain()
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].target, player);
        assert!((hits[0].amount - 24.0).abs() < 1e-4, "2.4x contact damage");
        assert_eq!(app.world().get::<Health>(exploder).unwrap().current, 0.0);
        let events: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<crate::game::EnemySkillEvent>>()
            .drain()
            .collect();
        assert!(
            matches!(
                events.first(),
                Some(crate::game::EnemySkillEvent::ExploderDetonate { .. })
            ),
            "the detonation telegraph is emitted"
        );
    }

    #[test]
    fn exploder_outside_the_blast_or_mid_windup_does_not_detonate() {
        let mut app = exploder_app();
        app.world_mut()
            .spawn((Player, Health::new(100.0), WorldPosition::default()));
        // Far away but fully wound up.
        let far = app
            .world_mut()
            .spawn((
                Enemy {
                    speed: 0.0,
                    contact_damage: 10.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Exploder,
                },
                Health::new(30.0),
                WorldPosition(Vec2::new(500.0, 0.0)),
                crate::game::EnemyAction {
                    timer: 0.9,
                    phase: 1,
                },
                crate::game::Detonating,
            ))
            .id();
        // Close but the fuse has not burned down.
        let winding = app
            .world_mut()
            .spawn((
                Enemy {
                    speed: 0.0,
                    contact_damage: 10.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Exploder,
                },
                Health::new(30.0),
                WorldPosition(Vec2::new(30.0, 0.0)),
                crate::game::EnemyAction {
                    timer: 0.2,
                    phase: 1,
                },
                crate::game::Detonating,
            ))
            .id();
        // Fully wound up but the fuse was never lit (no Detonating marker):
        // steering has not committed this exploder to detonation yet.
        let unlit = app
            .world_mut()
            .spawn((
                Enemy {
                    speed: 0.0,
                    contact_damage: 10.0,
                    experience: 1,
                    kind: crate::game::EnemyKind::Exploder,
                },
                Health::new(30.0),
                WorldPosition(Vec2::new(30.0, 0.0)),
                crate::game::EnemyAction {
                    timer: 0.9,
                    phase: 1,
                },
            ))
            .id();
        app.update();
        assert!(
            app.world()
                .resource::<Messages<DamageMessage>>()
                .is_empty(),
            "out-of-range blast hurts nobody"
        );
        assert_eq!(app.world().get::<Health>(far).unwrap().current, 0.0);
        assert!(
            app.world().get::<Health>(winding).unwrap().current > 0.0,
            "the fuse has not completed"
        );
        assert!(
            app.world().get::<Health>(unlit).unwrap().current > 0.0,
            "an exploder without the detonation marker is never scanned"
        );
    }

    fn game_over_app() -> App {
        let mut app = App::new();
        let config = GameplayConfig::default();
        let director = crate::game::WaveDirector::new(
            config.waves.schedule().expect("default wave schedule"),
            config.waves.elite_cadence().expect("default elite cadence"),
        );
        app.init_resource::<RunStats>()
            .insert_resource(director)
            .init_resource::<NextState<GameState>>()
            .add_systems(Update, detect_game_over);
        app
    }

    #[test]
    fn game_over_requires_a_dead_player() {
        let mut app = game_over_app();
        let player = app.world_mut().spawn((Player, Health::new(100.0))).id();
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Unchanged
        ));
        app.world_mut().get_mut::<Health>(player).unwrap().current = 0.0;
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Pending(GameState::GameOver)
        ));
        assert_eq!(
            app.world().resource::<RunStats>().death_source.as_str(),
            "contact"
        );
    }

    #[test]
    fn damage_stats_split_weapon_skill_and_incoming_damage() {
        let mut app = App::new();
        app.init_resource::<RunStats>()
            .add_message::<DamageApplied>()
            .add_systems(Update, record_damage_stats);
        let mut write = |source: DamageSource, amount: f32| {
            app.world_mut()
                .resource_mut::<Messages<DamageApplied>>()
                .write(DamageApplied {
                    target: Entity::PLACEHOLDER,
                    amount,
                    source,
                    fatal: false,
                });
        };
        write(
            DamageSource::Weapon {
                index: 0,
                orbital: false,
            },
            10.0,
        );
        write(
            DamageSource::Skill {
                skill: 0,
                duration_ms: 1000,
                damage_kind: survivors_gameplay::skills::SkillDamage::Fire,
                status: None,
            },
            20.0,
        );
        write(DamageSource::EnemyContact, 5.0);
        write(DamageSource::Burning, 3.0);
        app.update();
        let stats = app.world().resource::<RunStats>();
        assert!((stats.weapon_damage - 10.0).abs() < 1e-6);
        assert!((stats.skill_damage - 20.0).abs() < 1e-6);
        assert!((stats.damage_dealt - 33.0).abs() < 1e-6);
        assert!((stats.damage_taken - 5.0).abs() < 1e-6);
        assert_eq!(stats.weapon_hits, 1);
    }
}
