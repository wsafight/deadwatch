use super::super::{
    Arsenal, Health, PendingLevelUps, Player, PlayerBuild, RunKit, RunRng, RunStats,
    UpgradeChoices, UpgradeKind, WeaponCatalog, framework::FrameworkConfig, roll_choices,
};
use crate::app_state::GameState;
use bevy::prelude::*;
use survivors_gameplay::{
    builds::{AugmentState, ChooseUpgrade, RerollUpgrade, SkipUpgrade, UpgradeResponse},
    pickups::{ExperienceCollected, GoldCollected},
};

#[allow(clippy::too_many_arguments)]
pub fn collect_experience(
    mut collected: MessageReader<ExperienceCollected>,
    build: Res<PlayerBuild>,
    arsenal: Res<Arsenal>,
    catalog: Res<WeaponCatalog>,
    framework: Res<FrameworkConfig>,
    kit: Res<RunKit>,
    augments: Res<AugmentState>,
    mut stats: ResMut<RunStats>,
    mut pending: ResMut<PendingLevelUps>,
    mut choices: ResMut<UpgradeChoices>,
    mut rng: ResMut<RunRng>,
    mut next: ResMut<NextState<GameState>>,
) {
    let before = pending.0;
    let wisdom = build.value("xp_find").unwrap_or(1.0).max(0.1);
    for collected in collected.read() {
        let value = ((collected.value as f32) * wisdom).round() as u64;
        pending.0 = pending.0.saturating_add(stats.gain_experience(value));
    }
    if before == 0 && pending.0 > 0 {
        roll_choices(
            &mut choices,
            &build,
            &arsenal,
            &catalog,
            &mut rng,
            &framework,
            &kit,
            &augments,
            &[],
        );
        if choices.options().is_empty() {
            pending.0 = 0;
        } else {
            next.set(GameState::LevelUp);
        }
    }
}

pub fn collect_gold(mut collected: MessageReader<GoldCollected>, mut stats: ResMut<RunStats>) {
    for gold in collected.read() {
        stats.gold = stats.gold.saturating_add(gold.value);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_upgrade_selection(
    mut session: ResMut<super::super::replay::ReplaySession>,
    state: Res<State<GameState>>,
    mut requests: MessageReader<ChooseUpgrade>,
    mut responses: MessageWriter<UpgradeResponse>,
    mut build: ResMut<PlayerBuild>,
    catalog: Res<WeaponCatalog>,
    mut arsenal: ResMut<Arsenal>,
    mut pending: ResMut<PendingLevelUps>,
    mut choices: ResMut<UpgradeChoices>,
    mut rng: ResMut<RunRng>,
    framework: Res<FrameworkConfig>,
    kit: Res<RunKit>,
    mut augments: ResMut<AugmentState>,
    mut players: Query<&mut Health, With<Player>>,
    mut next: ResMut<NextState<GameState>>,
) {
    let mut consumed = false;
    for request in requests.read() {
        let result = if *state.get() != GameState::LevelUp
            || pending.0 == 0
            || consumed
            || !choices.accepts(request)
        {
            Err("upgrade request is stale or unavailable".into())
        } else {
            apply_choice(
                &request.choice,
                &mut build,
                &catalog,
                &mut arsenal,
                &mut augments,
                players.single_mut().ok(),
            )
        };
        if result.is_ok() {
            consumed = true;
            pending.0 -= 1;
            let tick = session.tick();
            if let Some(recording) = &mut session.capture {
                recording
                    .0
                    .metadata
                    .choices
                    .push((tick, request.choice.clone()));
            }
            choices.clear().expect("upgrade revision available");
            if pending.0 > 0 {
                roll_choices(
                    &mut choices,
                    &build,
                    &arsenal,
                    &catalog,
                    &mut rng,
                    &framework,
                    &kit,
                    &augments,
                    &[],
                );
            }
            if choices.options().is_empty() {
                pending.0 = 0;
                next.set(GameState::Playing);
            }
        }
        responses.write(UpgradeResponse {
            request: request.clone(),
            result,
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_skip(
    state: Res<State<GameState>>,
    mut skips: MessageReader<SkipUpgrade>,
    build: Res<PlayerBuild>,
    arsenal: Res<Arsenal>,
    catalog: Res<WeaponCatalog>,
    framework: Res<FrameworkConfig>,
    kit: Res<RunKit>,
    augments: Res<AugmentState>,
    mut stats: ResMut<RunStats>,
    mut pending: ResMut<PendingLevelUps>,
    mut choices: ResMut<UpgradeChoices>,
    mut rng: ResMut<RunRng>,
    mut next: ResMut<NextState<GameState>>,
) {
    for skip in skips.read() {
        if *state.get() != GameState::LevelUp
            || pending.0 == 0
            || skip.revision != choices.revision()
        {
            continue;
        }
        let (gold, xp) = skip_rewards(&build, &stats);
        stats.gold = stats.gold.saturating_add(gold);
        if xp > 0 {
            pending.0 = pending.0.saturating_add(stats.gain_experience(xp));
        }
        pending.0 = pending.0.saturating_sub(1);
        choices.clear().expect("upgrade revision available");
        if pending.0 > 0 {
            roll_choices(
                &mut choices,
                &build,
                &arsenal,
                &catalog,
                &mut rng,
                &framework,
                &kit,
                &augments,
                &[],
            );
        }
        if choices.options().is_empty() {
            pending.0 = 0;
            next.set(GameState::Playing);
        }
    }
}

pub fn skip_rewards(build: &PlayerBuild, stats: &RunStats) -> (u64, u64) {
    let greed = build.value("gold_find").unwrap_or(1.0).max(0.1);
    let wisdom = build.value("xp_find").unwrap_or(1.0).max(0.1);
    let gold = (12.0 * greed).round() as u64;
    let xp = stats
        .progression
        .required()
        .map_or(0, |required| ((required as f32) * 0.4 * wisdom).round() as u64);
    (gold, xp)
}

#[allow(clippy::too_many_arguments)]
pub fn apply_reroll(
    state: Res<State<GameState>>,
    mut rerolls: MessageReader<RerollUpgrade>,
    build: Res<PlayerBuild>,
    arsenal: Res<Arsenal>,
    catalog: Res<WeaponCatalog>,
    framework: Res<FrameworkConfig>,
    mut kit: ResMut<RunKit>,
    augments: Res<AugmentState>,
    mut choices: ResMut<UpgradeChoices>,
    mut rng: ResMut<RunRng>,
) {
    for reroll in rerolls.read() {
        if *state.get() != GameState::LevelUp
            || reroll.revision != choices.revision()
            || kit.remaining_rerolls == 0
        {
            continue;
        }
        kit.remaining_rerolls -= 1;
        let previous = choices.options().to_vec();
        roll_choices(
            &mut choices,
            &build,
            &arsenal,
            &catalog,
            &mut rng,
            &framework,
            &kit,
            &augments,
            &previous,
        );
    }
}

fn apply_choice(
    choice: &UpgradeKind,
    build: &mut PlayerBuild,
    catalog: &WeaponCatalog,
    arsenal: &mut Arsenal,
    augments: &mut AugmentState,
    health: Option<Mut<Health>>,
) -> Result<(), String> {
    let mut health = health.ok_or("player is unavailable")?;
    if !health.current.is_finite() || health.current <= 0.0 {
        return Err("player is dead or invalid".into());
    }
    match choice {
        UpgradeKind::Weapon(id) => {
            let (_, weapon) = catalog.find(id.as_str()).ok_or("unknown weapon")?;
            arsenal
                .0
                .equip_or_upgrade(weapon.id.clone(), weapon.levels.len() as u32)
                .map_err(|e| format!("{e:?}"))?;
        }
        UpgradeKind::Passive(id) => {
            let before = build.stat("health");
            let applied = build.upgrade(id.as_str())?;
            health.max += build.stat("health") - before;
            health.current = health.current.min(health.max);
            health.heal(applied.healing);
        }
        UpgradeKind::Augment { skill, id } => {
            augments.bind(skill.clone(), id.clone())?;
        }
    }
    Ok(())
}
