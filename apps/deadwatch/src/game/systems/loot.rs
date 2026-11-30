use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use survivors_core::spawn_pooled;

use super::super::{
    Elite, Enemy, EnemyDrop, EnemyDropTables, EnemyKind, ExperienceGem, GameplayConfig, GoldPickup,
    HealingPickup, Health, InactiveExperienceGem, InactiveGoldPickup, InactiveHealingPickup,
    OverflowExperience, OverflowGold, PickupAge, PlayerBuild, RunEntity, RunRng, RunStats,
    WorldPosition, chests::WorldChest,
};
use super::release_enemy;

const MAX_CORPSE_BLOCKS: usize = 12;

type DeadEnemyRecord = (
    u64,
    Entity,
    Vec2,
    Enemy,
    bool,
    bool,
    Option<super::super::EliteAffix>,
);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn resolve_enemy_deaths(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    mut run_rng: ResMut<RunRng>,
    mut stats: ResMut<RunStats>,
    mut drop_tables: ResMut<EnemyDropTables>,
    enemies: Query<
        (
            Entity,
            &WorldPosition,
            &Health,
            &Enemy,
            Option<&Elite>,
            Option<&super::super::Boss>,
            Option<&super::super::EliteAffix>,
        ),
        (Without<super::super::Player>, Changed<Health>),
    >,
    mut objective: ResMut<super::super::objective::RunObjective>,
    inactive_gems: Query<Entity, With<InactiveExperienceGem>>,
    inactive_healing: Query<Entity, With<InactiveHealingPickup>>,
    gems: Query<(), With<ExperienceGem>>,
    healing: Query<(), With<HealingPickup>>,
    mut overflow: ResMut<OverflowExperience>,
    mut gold: GoldDrops,
    ids: Query<&super::super::identity::SimId>,
    mut defeated: MessageWriter<survivors_gameplay::ActorDefeated>,
    framework: Res<super::super::framework::FrameworkConfig>,
) {
    gold.dead.clear();
    for (entity, position, health, enemy, elite, boss, affix) in &enemies {
        if health.current > 0.0 {
            continue;
        }
        let sim_id = ids.get(entity).map_or(entity.to_bits(), |id| id.0);
        gold.dead.push((
            sim_id,
            entity,
            position.0,
            *enemy,
            elite.is_some(),
            boss.is_some(),
            affix.copied(),
        ));
    }
    if gold.dead.is_empty() {
        return;
    }
    gold.dead.sort_unstable_by_key(|entry| entry.0);

    let mut gem_slots = config.pickup_budget.gems.saturating_sub(gems.iter().len());
    let mut healing_slots = config
        .pickup_budget
        .healing
        .saturating_sub(healing.iter().len());
    let mut gold_slots = config
        .pickup_budget
        .golds
        .saturating_sub(gold.active.iter().len());
    let mut corpse_slots = MAX_CORPSE_BLOCKS.saturating_sub(gold.corpses.iter().len());
    let mut pooled_gems = inactive_gems.iter();
    let mut pooled_healing = inactive_healing.iter();
    let mut pooled_gold = gold.inactive.iter();
    let greed = gold.build.value("gold_find").unwrap_or(1.0).max(0.1);

    for (_, entity, drop_position, enemy, is_elite, is_boss, affix) in gold.dead.drain(..) {
        defeated.write(survivors_gameplay::ActorDefeated {
            position: drop_position,
            importance: if is_boss { 2 } else { u8::from(is_elite) },
        });
        objective.boss_defeated |= is_boss;
        if matches!(affix, Some(super::super::EliteAffix::Volatile)) {
            gold.skill_events
                .write(super::super::EnemySkillEvent::VolatileNova {
                    origin: drop_position,
                    radius: 110.0,
                });
            if let Ok((player, player_pos)) = gold.players.single()
                && player_pos.0.distance_squared(drop_position) < 110.0 * 110.0
            {
                stats.pending_hit = "volatile".into();
                gold.damage.write(super::super::DamageMessage {
                    target: player,
                    amount: enemy.contact_damage * 1.8,
                    source: super::super::DamageSource::EnemyContact,
                });
            }
        }
        if matches!(enemy.kind, EnemyKind::Walker) && corpse_slots > 0 {
            corpse_slots -= 1;
            commands.spawn((
                super::super::CorpseBlock { remaining: 0.85 },
                RunEntity,
                super::super::Collider { radius: 12.0 },
                WorldPosition(drop_position),
            ));
        }
        if is_elite && run_rng.range_f32(0.0, 1.0) < framework.chests.elite_chance {
            commands.spawn((
                WorldChest {
                    rarity: survivors_gameplay::builds::ChestRarity::Normal,
                },
                RunEntity,
                WorldPosition(drop_position),
            ));
        }
        release_enemy(&mut commands, entity);
        stats.kills = stats.kills.saturating_add(1);
        stats.combo = stats.combo.saturating_add(1);
        stats.combo_timer = 3.6;
        stats.best_combo = stats.best_combo.max(stats.combo);
        let streak_bonus = 1.0 + ((stats.combo / 20).min(5) as f32) * 0.12;
        let curse_bonus = gold
            .curse
            .as_deref()
            .map_or(1.0, |c| c.tier.reward_mult());
        let coins = gold_drop(
            enemy.kind,
            is_elite,
            is_boss,
            greed * streak_bonus * curse_bonus,
        );
        if gold_slots == 0 {
            gold.overflow.0 = gold.overflow.0.saturating_add(coins);
        } else {
            gold_slots -= 1;
            spawn_pooled::<InactiveGoldPickup, _>(
                &mut commands,
                &mut pooled_gold,
                (
                    GoldPickup { value: coins },
                    PickupAge::default(),
                    RunEntity,
                    WorldPosition(drop_position + Vec2::new(-16.0, 8.0)),
                ),
            );
        }

        for drop in drop_tables.roll(is_elite, config.pickup.heal_drop_frequency, &mut run_rng) {
            match drop {
                EnemyDrop::Experience => {
                    if gem_slots == 0 {
                        overflow.0 = overflow.0.saturating_add(u64::from(enemy.experience));
                        continue;
                    }
                    gem_slots -= 1;
                    let bundle = (
                        ExperienceGem {
                            value: u64::from(enemy.experience),
                        },
                        PickupAge::default(),
                        RunEntity,
                        WorldPosition(drop_position),
                    );
                    spawn_pooled::<InactiveExperienceGem, _>(
                        &mut commands,
                        &mut pooled_gems,
                        bundle,
                    );
                }
                EnemyDrop::Healing => {
                    if healing_slots == 0 {
                        continue;
                    }
                    healing_slots -= 1;
                    let bundle = (
                        HealingPickup {
                            amount: config.pickup.heal_amount,
                        },
                        PickupAge::default(),
                        RunEntity,
                        WorldPosition(drop_position + Vec2::new(18.0, 0.0)),
                    );
                    spawn_pooled::<InactiveHealingPickup, _>(
                        &mut commands,
                        &mut pooled_healing,
                        bundle,
                    );
                }
            }
        }
    }
}

type GoldDropPlayerFilter = (With<super::super::Player>, Without<Enemy>);

#[derive(SystemParam)]
pub(crate) struct GoldDrops<'w, 's> {
    inactive: Query<'w, 's, Entity, With<InactiveGoldPickup>>,
    active: Query<'w, 's, (), With<GoldPickup>>,
    corpses: Query<'w, 's, (), With<super::super::CorpseBlock>>,
    dead: Local<'s, Vec<DeadEnemyRecord>>,
    overflow: ResMut<'w, OverflowGold>,
    build: Res<'w, PlayerBuild>,
    curse: Option<Res<'w, super::super::curse::RunCurse>>,
    damage: MessageWriter<'w, super::super::DamageMessage>,
    skill_events: MessageWriter<'w, super::super::EnemySkillEvent>,
    players: Query<'w, 's, (Entity, &'static WorldPosition), GoldDropPlayerFilter>,
}

fn gold_drop(kind: EnemyKind, elite: bool, boss: bool, greed: f32) -> u64 {
    let base = if boss {
        40.0
    } else if elite {
        10.0
    } else if matches!(kind, EnemyKind::Brute) {
        3.0
    } else {
        1.0
    };
    (base * greed).round().max(1.0) as u64
}

#[cfg(test)]
mod tests {
    use crate::game::objective;
    use super::*;

    #[test]
    fn gold_drop_never_pays_less_than_one_coin() {
        assert_eq!(gold_drop(EnemyKind::Walker, false, false, 0.0), 1);
        assert_eq!(gold_drop(EnemyKind::Walker, false, false, 0.1), 1);
    }

    #[test]
    fn gold_drop_scales_with_rank_and_greed() {
        assert_eq!(gold_drop(EnemyKind::Walker, false, false, 1.0), 1);
        assert_eq!(gold_drop(EnemyKind::Brute, false, false, 1.0), 3);
        assert_eq!(gold_drop(EnemyKind::Walker, true, false, 1.0), 10);
        assert_eq!(gold_drop(EnemyKind::Walker, false, true, 1.0), 40);
        assert!(gold_drop(EnemyKind::Walker, false, true, 2.0) > gold_drop(EnemyKind::Walker, false, true, 1.0));
    }

    fn loot_app() -> App {
        let mut app = App::new();
        app.init_resource::<GameplayConfig>()
            .init_resource::<RunRng>()
            .init_resource::<RunStats>()
            .init_resource::<EnemyDropTables>()
            .init_resource::<objective::RunObjective>()
            .init_resource::<OverflowExperience>()
            .init_resource::<OverflowGold>()
            .init_resource::<PlayerBuild>()
            .init_resource::<crate::game::framework::FrameworkConfig>()
            .add_message::<survivors_gameplay::ActorDefeated>()
            .add_message::<crate::game::DamageMessage>()
            .add_message::<crate::game::EnemySkillEvent>()
            .add_systems(Update, resolve_enemy_deaths);
        app
    }

    fn spawn_dead_walker(app: &mut App, position: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                Enemy {
                    speed: 10.0,
                    contact_damage: 1.0,
                    experience: 8,
                    kind: EnemyKind::Walker,
                },
                WorldPosition(position),
                Health {
                    current: 0.0,
                    max: 10.0,
                },
            ))
            .id()
    }

    #[test]
    fn gems_overflow_once_the_pickup_budget_is_exhausted() {
        let mut app = loot_app();
        app.world_mut()
            .resource_mut::<GameplayConfig>()
            .pickup_budget
            .gems = 0;
        spawn_dead_walker(&mut app, Vec2::ZERO);
        app.update();
        assert_eq!(app.world().resource::<OverflowExperience>().0, 8);
        assert!(
            app.world_mut()
                .query_filtered::<Entity, With<ExperienceGem>>()
                .iter(app.world())
                .next()
                .is_none()
        );
    }

    #[test]
    fn gem_budget_spawns_real_gems_before_overflowing() {
        let mut app = loot_app();
        app.world_mut()
            .resource_mut::<GameplayConfig>()
            .pickup_budget
            .gems = 1;
        spawn_dead_walker(&mut app, Vec2::ZERO);
        spawn_dead_walker(&mut app, Vec2::new(10.0, 0.0));
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<ExperienceGem>>()
                .iter(app.world())
                .count(),
            1
        );
        assert_eq!(app.world().resource::<OverflowExperience>().0, 8);
    }

    #[test]
    fn deaths_after_the_first_scan_are_still_detected() {
        // Regression guard for the Changed<Health> filter: an enemy that
        // survives its first frames must still be reaped when a later hit
        // mutates its health to zero.
        let mut app = loot_app();
        let enemy = app
            .world_mut()
            .spawn((
                Enemy {
                    speed: 10.0,
                    contact_damage: 1.0,
                    experience: 8,
                    kind: EnemyKind::Walker,
                },
                WorldPosition(Vec2::ZERO),
                Health::new(10.0),
            ))
            .id();
        app.update();
        app.update();
        assert!(
            app.world().get::<Enemy>(enemy).is_some(),
            "a living enemy is never reaped"
        );
        app.world_mut().get_mut::<Health>(enemy).unwrap().current = 0.0;
        app.update();
        assert!(
            app.world().get::<Enemy>(enemy).is_none(),
            "the death must be detected after a late health mutation"
        );
    }

    #[test]
    fn kills_increment_stats_and_combo() {
        let mut app = loot_app();
        spawn_dead_walker(&mut app, Vec2::ZERO);
        spawn_dead_walker(&mut app, Vec2::new(10.0, 0.0));
        app.update();
        let stats = app.world().resource::<RunStats>();
        assert_eq!(stats.kills, 2);
        assert_eq!(stats.combo, 2);
        assert_eq!(stats.best_combo, 2);
        assert!(stats.combo_timer > 0.0);
    }

    #[test]
    fn boss_death_marks_the_objective() {
        let mut app = loot_app();
        app.world_mut().spawn((
            Enemy {
                speed: 10.0,
                contact_damage: 1.0,
                experience: 100,
                kind: EnemyKind::Brute,
            },
            WorldPosition(Vec2::ZERO),
            Health {
                current: 0.0,
                max: 10.0,
            },
            objective::Boss::default(),
        ));
        app.update();
        assert!(app.world().resource::<objective::RunObjective>().boss_defeated);
        let defeated: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<survivors_gameplay::ActorDefeated>>()
            .drain()
            .collect();
        assert_eq!(defeated.len(), 1);
        assert_eq!(defeated[0].importance, 2);
    }

    #[test]
    fn walker_corpses_are_capped_per_frame() {
        let mut app = loot_app();
        for idx in 0..20 {
            spawn_dead_walker(&mut app, Vec2::new(idx as f32, 0.0));
        }
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<crate::game::CorpseBlock>>()
                .iter(app.world())
                .count(),
            MAX_CORPSE_BLOCKS
        );
    }

    #[test]
    fn living_enemies_are_not_collected() {
        let mut app = loot_app();
        app.world_mut().spawn((
            Enemy {
                speed: 10.0,
                contact_damage: 1.0,
                experience: 8,
                kind: EnemyKind::Walker,
            },
            WorldPosition(Vec2::ZERO),
            Health::new(10.0),
        ));
        app.update();
        assert_eq!(app.world().resource::<RunStats>().kills, 0);
        assert!(
            app.world()
                .resource::<Messages<survivors_gameplay::ActorDefeated>>()
                .is_empty()
        );
    }
}
