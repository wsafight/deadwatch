use bevy::prelude::*;
use survivors_core::spawn_pooled;

use super::super::{
    Elite, Enemy, EnemyDrop, EnemyDropTables, ExperienceGem, GameplayConfig, HealingPickup, Health,
    InactiveExperienceGem, InactiveHealingPickup, OverflowExperience, PickupAge, RunEntity, RunRng,
    RunStats, WorldPosition,
};
use super::release_enemy;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn resolve_enemy_deaths(
    mut commands: Commands,
    config: Res<GameplayConfig>,
    mut run_rng: ResMut<RunRng>,
    mut stats: ResMut<RunStats>,
    mut drop_tables: ResMut<EnemyDropTables>,
    enemies: Query<(
        Entity,
        &WorldPosition,
        &Health,
        &Enemy,
        Option<&Elite>,
        Option<&super::super::Boss>,
    )>,
    mut objective: ResMut<super::super::objective::RunObjective>,
    inactive_gems: Query<Entity, With<InactiveExperienceGem>>,
    inactive_healing: Query<Entity, With<InactiveHealingPickup>>,
    gems: Query<(), With<ExperienceGem>>,
    healing: Query<(), With<HealingPickup>>,
    mut overflow: ResMut<OverflowExperience>,
    ids: Query<&super::super::identity::SimId>,
    mut defeated: MessageWriter<survivors_gameplay::ActorDefeated>,
) {
    let mut gem_slots = config.pickup_budget.gems.saturating_sub(gems.iter().len());
    let mut healing_slots = config
        .pickup_budget
        .healing
        .saturating_sub(healing.iter().len());
    let mut pooled_gems = inactive_gems.iter();
    let mut pooled_healing = inactive_healing.iter();

    let mut ordered: Vec<_> = enemies.iter().collect();
    ordered.sort_by_key(|enemy| ids.get(enemy.0).map_or(enemy.0.to_bits(), |id| id.0));
    for (entity, position, health, enemy, elite, boss) in ordered {
        if health.current > 0.0 {
            continue;
        }

        let drop_position = position.0;
        defeated.write(survivors_gameplay::ActorDefeated {
            position: drop_position,
            importance: if boss.is_some() {
                2
            } else {
                u8::from(elite.is_some())
            },
        });
        objective.boss_defeated |= boss.is_some();
        release_enemy(&mut commands, entity);
        stats.kills = stats.kills.saturating_add(1);

        for drop in drop_tables.roll(
            elite.is_some(),
            config.pickup.heal_drop_frequency,
            &mut run_rng,
        ) {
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
