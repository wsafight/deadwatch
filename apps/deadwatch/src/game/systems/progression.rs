use super::super::{
    Arsenal, Health, PendingLevelUps, Player, PlayerBuild, RunRng, RunStats, UpgradeChoices,
    UpgradeKind, WeaponCatalog, roll_choices,
};
use crate::app_state::GameState;
use bevy::prelude::*;
use survivors_gameplay::{
    builds::{ChooseUpgrade, UpgradeResponse},
    pickups::ExperienceCollected,
};

#[allow(clippy::too_many_arguments)]
pub fn collect_experience(
    mut collected: MessageReader<ExperienceCollected>,
    build: Res<PlayerBuild>,
    arsenal: Res<Arsenal>,
    catalog: Res<WeaponCatalog>,
    mut stats: ResMut<RunStats>,
    mut pending: ResMut<PendingLevelUps>,
    mut choices: ResMut<UpgradeChoices>,
    mut rng: ResMut<RunRng>,
    mut next: ResMut<NextState<GameState>>,
) {
    let before = pending.0;
    for collected in collected.read() {
        pending.0 = pending
            .0
            .saturating_add(stats.gain_experience(collected.value));
    }
    if before == 0 && pending.0 > 0 {
        roll_choices(&mut choices, &build, &arsenal, &catalog, &mut rng);
        if choices.options().is_empty() {
            pending.0 = 0;
        } else {
            next.set(GameState::LevelUp);
        }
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
                roll_choices(&mut choices, &build, &arsenal, &catalog, &mut rng);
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

fn apply_choice(
    choice: &UpgradeKind,
    build: &mut PlayerBuild,
    catalog: &WeaponCatalog,
    arsenal: &mut Arsenal,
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
    }
    Ok(())
}
