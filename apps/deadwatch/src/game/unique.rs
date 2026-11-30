use super::{
    DamageApplied, DamageMessage, DamageSource, Enemy, EnemySpatialIndex, GameplayConfig, Health,
    Player, PlayerBuild, Velocity, WorldPosition, identity,
};
use bevy::prelude::*;
use survivors_gameplay::skills::{SkillFeedback, SkillKind};

#[derive(Component, Default)]
pub struct UniqueState {
    pub moving: f32,
    pub first_aid: f32,
    pub unhurt: f32,
    pub gale_ready: bool,
    pub reflect: f32,
    pub dodge_charges: u32,
    pub dodge_recharge: f32,
    pub dodge_max: u32,
    pub qi_hits: u32,
    pub axe_spin: f32,
    pub weapon_surge: f32,
}

pub fn max_dodge_charges(config: &GameplayConfig, build: &PlayerBuild) -> u32 {
    let extra = build.value("dodge_charges").unwrap_or(0.0).max(0.0).floor() as u32;
    config
        .player
        .dodge_charges
        .saturating_add(extra)
        .clamp(1, 8)
}

pub fn recharge_dodge(state: &mut UniqueState, dt: f32, max: u32, interval: f32) {
    state.dodge_max = max;
    if state.dodge_charges > max {
        state.dodge_charges = max;
    }
    if state.dodge_charges >= max {
        state.dodge_recharge = 0.0;
        return;
    }
    if interval <= 0.0 {
        state.dodge_charges = max;
        state.dodge_recharge = 0.0;
        return;
    }
    if state.dodge_recharge <= 0.0 {
        state.dodge_recharge = interval;
    }
    state.dodge_recharge -= dt;
    while state.dodge_charges < max && state.dodge_recharge <= 0.0 {
        state.dodge_charges += 1;
        if state.dodge_charges >= max {
            state.dodge_recharge = 0.0;
            break;
        }
        state.dodge_recharge += interval;
    }
}

pub fn tick_unique(
    time: Res<Time<Fixed>>,
    config: Res<GameplayConfig>,
    build: Res<PlayerBuild>,
    mut players: Query<(&Velocity, &mut UniqueState), With<Player>>,
) {
    let Ok((velocity, mut state)) = players.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    if velocity.0.length_squared() > 1.0 {
        state.moving += dt;
    } else {
        state.moving = 0.0;
        state.gale_ready = false;
    }
    if build.rank("gale") >= 3 && state.moving >= 1.5 {
        state.gale_ready = true;
    }
    state.first_aid = (state.first_aid - dt).max(0.0);
    state.unhurt += dt;
    state.reflect = (state.reflect - dt).max(0.0);
    state.axe_spin = (state.axe_spin - dt).max(0.0);
    state.weapon_surge = (state.weapon_surge - dt).max(0.0);
    recharge_dodge(
        &mut state,
        dt,
        max_dodge_charges(&config, &build),
        config.player.dodge_recharge,
    );
}

pub fn gale_speed(build: &PlayerBuild, state: &UniqueState) -> f32 {
    let rank = build.rank("gale");
    if rank == 0 || state.moving < 1.5 {
        1.0
    } else if rank >= 3 {
        1.14
    } else {
        1.08
    }
}

pub fn gale_area_bonus(build: &PlayerBuild, state: &UniqueState) -> f32 {
    if build.rank("gale") >= 3 && state.gale_ready {
        1.25
    } else {
        1.0
    }
}

pub fn weakness_multiplier(build: &PlayerBuild, ratio: f32) -> f32 {
    if build.rank("weakness") == 0 || ratio >= 0.30 {
        1.0
    } else if build.rank("weakness") >= 3 {
        1.20
    } else {
        1.12
    }
}

pub fn first_aid_heal(rank: u32) -> (f32, f32) {
    if rank >= 3 { (14.0, 8.0) } else { (8.0, 12.0) }
}

pub fn iron_reduction(rank: u32) -> f32 {
    if rank == 0 {
        0.0
    } else if rank >= 3 {
        0.35
    } else {
        0.20
    }
}

pub fn combust_chance(rank: u32) -> f32 {
    if rank == 0 {
        0.0
    } else if rank >= 3 {
        0.50
    } else {
        0.30
    }
}

pub fn echo_chance(rank: u32) -> f32 {
    if rank == 0 {
        0.0
    } else if rank >= 3 {
        0.35
    } else {
        0.20
    }
}

pub fn echo_jumps(rank: u32) -> u8 {
    if rank >= 3 { 4 } else { 2 }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn proc_uniques(
    mut applied: MessageReader<DamageApplied>,
    mut damage: MessageWriter<DamageMessage>,
    mut feedback: MessageWriter<SkillFeedback>,
    build: Res<PlayerBuild>,
    index: Res<EnemySpatialIndex>,
    players: Query<Entity, With<Player>>,
    enemies: Query<
        (
            Entity,
            &WorldPosition,
            &Health,
            &super::battle::Combatant,
            &identity::SimId,
        ),
        With<Enemy>,
    >,
    mut rng: ResMut<super::RunRng>,
    mut stats: ResMut<super::RunStats>,
) {
    let Ok(player) = players.single() else {
        return;
    };
    let echo = echo_chance(build.rank("echo"));
    let jumps = echo_jumps(build.rank("echo"));
    let combust = combust_chance(build.rank("combust"));
    for hit in applied.read() {
        if !hit.fatal {
            continue;
        }
        let Ok((_, position, _, combatant, _)) = enemies.get(hit.target) else {
            continue;
        };
        if echo > 0.0 && rng.range_f32(0.0, 1.0) < echo {
            let dealt = chain_from(
                position.0,
                jumps,
                18.0,
                &index,
                &enemies,
                hit.target,
                &mut damage,
                &mut feedback,
                player,
            );
            stats.unique_damage += dealt;
        }
        if combust > 0.0
            && combatant
                .effects
                .get(super::battle::Status::Burning)
                .is_some()
            && rng.range_f32(0.0, 1.0) < combust
        {
            let dealt = explode_at(
                position.0,
                90.0,
                22.0,
                &index,
                &enemies,
                hit.target,
                &mut damage,
                &mut feedback,
                player,
            );
            stats.unique_damage += dealt;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn chain_from(
    origin: Vec2,
    jumps: u8,
    amount: f32,
    index: &EnemySpatialIndex,
    enemies: &Query<
        (
            Entity,
            &WorldPosition,
            &Health,
            &super::battle::Combatant,
            &identity::SimId,
        ),
        With<Enemy>,
    >,
    skip: Entity,
    damage: &mut MessageWriter<DamageMessage>,
    feedback: &mut MessageWriter<SkillFeedback>,
    actor: Entity,
) -> f32 {
    let mut from = origin;
    let mut total = 0.0;
    let mut used = vec![skip];
    for _ in 0..jumps {
        let mut best = None;
        for entity in index.nearby(from, 180.0) {
            if used.contains(&entity) {
                continue;
            }
            let Ok((_, position, health, _, id)) = enemies.get(entity) else {
                continue;
            };
            if health.current <= 0.0 {
                continue;
            }
            let distance = position.0.distance_squared(from);
            if best.is_none_or(|(_, _, best_distance, best_id)| {
                distance < best_distance || (distance == best_distance && id.0 < best_id)
            }) {
                best = Some((entity, position.0, distance, id.0));
            }
        }
        let Some((entity, position, _, _)) = best else {
            break;
        };
        used.push(entity);
        damage.write(DamageMessage {
            target: entity,
            amount,
            source: DamageSource::Ability,
        });
        feedback.write(SkillFeedback {
            actor,
            kind: SkillKind::Lightning,
            from,
            to: position,
            radius: 8.0,
        });
        total += amount;
        from = position;
    }
    total
}

#[allow(clippy::too_many_arguments)]
fn explode_at(
    origin: Vec2,
    radius: f32,
    amount: f32,
    index: &EnemySpatialIndex,
    enemies: &Query<
        (
            Entity,
            &WorldPosition,
            &Health,
            &super::battle::Combatant,
            &identity::SimId,
        ),
        With<Enemy>,
    >,
    skip: Entity,
    damage: &mut MessageWriter<DamageMessage>,
    feedback: &mut MessageWriter<SkillFeedback>,
    actor: Entity,
) -> f32 {
    let mut total = 0.0;
    for entity in index.nearby(origin, radius) {
        if entity == skip {
            continue;
        }
        let Ok((_, position, health, _, _)) = enemies.get(entity) else {
            continue;
        };
        if health.current <= 0.0 || position.0.distance_squared(origin) > radius * radius {
            continue;
        }
        damage.write(DamageMessage {
            target: entity,
            amount,
            source: DamageSource::Ability,
        });
        total += amount;
    }
    feedback.write(SkillFeedback {
        actor,
        kind: SkillKind::Meteor,
        from: origin,
        to: origin,
        radius,
    });
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iron_wall_does_nothing_until_ranked() {
        assert_eq!(iron_reduction(0), 0.0);
        assert_eq!(iron_reduction(1), 0.20);
        assert_eq!(iron_reduction(3), 0.35);
    }

    #[test]
    fn echo_scales_chance_and_jumps_at_rank_three() {
        assert_eq!(echo_chance(0), 0.0);
        assert_eq!(echo_chance(1), 0.20);
        assert_eq!(echo_chance(3), 0.35);
        assert_eq!(echo_jumps(1), 2);
        assert_eq!(echo_jumps(3), 4);
    }

    #[test]
    fn first_aid_heals_more_and_cools_faster_at_rank_three() {
        assert_eq!(first_aid_heal(1), (8.0, 12.0));
        assert_eq!(first_aid_heal(3), (14.0, 8.0));
    }

    #[test]
    fn combust_does_not_trigger_without_rank() {
        assert_eq!(combust_chance(0), 0.0);
        assert_eq!(combust_chance(1), 0.30);
        assert_eq!(combust_chance(3), 0.50);
    }

    #[test]
    fn weakness_ignores_healthy_targets() {
        let mut build = PlayerBuild::default();
        build.upgrade("weakness").unwrap();
        assert_eq!(weakness_multiplier(&build, 0.5), 1.0);
        assert_eq!(weakness_multiplier(&build, 0.2), 1.12);
        build.upgrade("weakness").unwrap();
        build.upgrade("weakness").unwrap();
        assert_eq!(weakness_multiplier(&build, 0.1), 1.20);
    }

    #[test]
    fn gale_area_bonus_requires_rank_three_and_full_stacks() {
        let mut build = PlayerBuild::default();
        build.upgrade("gale").unwrap();
        let mut state = UniqueState {
            moving: 2.0,
            ..Default::default()
        };
        assert_eq!(gale_area_bonus(&build, &state), 1.0);
        build.upgrade("gale").unwrap();
        build.upgrade("gale").unwrap();
        state.gale_ready = true;
        assert_eq!(gale_area_bonus(&build, &state), 1.25);
        assert!((gale_speed(&build, &state) - 1.14).abs() < 0.0001);
    }

    #[test]
    fn dodge_recharges_one_charge_at_a_time() {
        let mut state = UniqueState {
            dodge_charges: 0,
            dodge_max: 2,
            dodge_recharge: 0.0,
            ..Default::default()
        };
        recharge_dodge(&mut state, 5.5, 2, 5.5);
        assert_eq!(state.dodge_charges, 1);
        assert!((state.dodge_recharge - 5.5).abs() < 0.0001);
        recharge_dodge(&mut state, 5.5, 2, 5.5);
        assert_eq!(state.dodge_charges, 2);
        assert_eq!(state.dodge_recharge, 0.0);
        recharge_dodge(&mut state, 5.5, 2, 5.5);
        assert_eq!(state.dodge_charges, 2);
        assert_eq!(state.dodge_recharge, 0.0);
    }

    #[test]
    fn dodge_recharge_handles_zero_interval_and_overfill() {
        let mut state = UniqueState {
            dodge_charges: 0,
            ..Default::default()
        };
        recharge_dodge(&mut state, 0.016, 3, 0.0);
        assert_eq!(state.dodge_charges, 3, "zero interval recharges instantly");
        state.dodge_charges = 9;
        recharge_dodge(&mut state, 0.016, 3, 5.0);
        assert_eq!(state.dodge_charges, 3, "over-max charges clamp down");
        assert_eq!(state.dodge_recharge, 0.0);
    }

    #[test]
    fn max_dodge_charges_stays_within_one_to_eight() {
        let config = GameplayConfig::default();
        let build = PlayerBuild::default();
        let charges = max_dodge_charges(&config, &build);
        assert!((1..=8).contains(&charges));
    }
}
