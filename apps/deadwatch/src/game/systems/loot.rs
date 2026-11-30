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
        Without<super::super::Player>,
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
