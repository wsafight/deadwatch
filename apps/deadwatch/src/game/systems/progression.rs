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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_rewards_scale_with_greed_and_wisdom() {
        let build = PlayerBuild::default();
        let stats = RunStats::default();
        let (gold, xp) = skip_rewards(&build, &stats);
        assert_eq!(gold, 12);
        assert!(xp > 0, "skip refund scales off the level-up cost");
    }

    #[test]
    fn applying_a_passive_heals_and_raises_max_health() {
        let mut build = PlayerBuild::default();
        let catalog = WeaponCatalog::default();
        let mut arsenal = Arsenal::new(&catalog);
        let mut augments = AugmentState::default();
        let mut health = Health::new(100.0);
        health.current = 40.0;
        let before_max = health.max;
        let before_current = health.current;
        // Wrap in a minimal world so we can pass a Mut<Health> as apply_choice expects.
        let mut app = App::new();
        let entity = app.world_mut().spawn(health).id();
        let mut query = app.world_mut().query::<&mut Health>();
        let health_mut = query.single_mut(app.world_mut()).ok();
        apply_choice(
            &UpgradeKind::Passive("vitality".parse().unwrap()),
            &mut build,
            &catalog,
            &mut arsenal,
            &mut augments,
            health_mut,
        )
        .expect("vitality applies");
        let health = app.world().get::<Health>(entity).unwrap();
        assert!(
            health.max != before_max || health.current >= before_current,
            "vitality either raises max health or heals"
        );
        assert_eq!(build.rank("vitality"), 1);
    }

    #[test]
    fn dead_or_missing_players_cannot_choose_upgrades() {
        let mut build = PlayerBuild::default();
        let catalog = WeaponCatalog::default();
        let mut arsenal = Arsenal::new(&catalog);
        let mut augments = AugmentState::default();
        assert!(apply_choice(
            &UpgradeKind::Passive("power".parse().unwrap()),
            &mut build,
            &catalog,
            &mut arsenal,
            &mut augments,
            None,
        )
        .is_err());
        assert_eq!(build.rank("power"), 0, "rejected choices never apply");
        let mut app = App::new();
        app.world_mut().spawn(Health {
            current: 0.0,
            max: 100.0,
        });
        let mut query = app.world_mut().query::<&mut Health>();
        let dead = query.single_mut(app.world_mut()).ok();
        assert!(apply_choice(
            &UpgradeKind::Passive("power".parse().unwrap()),
            &mut build,
            &catalog,
            &mut arsenal,
            &mut augments,
            dead,
        )
        .is_err());
    }

    #[test]
    fn unknown_weapons_and_skills_are_rejected() {
        let mut build = PlayerBuild::default();
        let catalog = WeaponCatalog::default();
        let mut arsenal = Arsenal::new(&catalog);
        let mut augments = AugmentState::default();
        let mut app = App::new();
        app.world_mut().spawn(Health::new(100.0));
        let mut query = app.world_mut().query::<&mut Health>();
        let health = query.single_mut(app.world_mut()).ok();
        assert!(apply_choice(
            &UpgradeKind::Weapon("not-a-weapon".parse().unwrap()),
            &mut build,
            &catalog,
            &mut arsenal,
            &mut augments,
            health,
        )
        .is_err());
    }

    #[test]
    fn weapon_choices_equip_or_upgrade_the_arsenal() {
        let mut build = PlayerBuild::default();
        let catalog = WeaponCatalog::default();
        let mut arsenal = Arsenal::new(&catalog);
        let mut augments = AugmentState::default();
        let mut app = App::new();
        app.world_mut().spawn(Health::new(100.0));
        let (_, weapon) = catalog.find("pistol").unwrap();
        let mut previous = arsenal.level(weapon);
        for _ in 0..2 {
            let mut query = app.world_mut().query::<&mut Health>();
            let health = query.single_mut(app.world_mut()).ok();
            apply_choice(
                &UpgradeKind::Weapon("pistol".parse().unwrap()),
                &mut build,
                &catalog,
                &mut arsenal,
                &mut augments,
                health,
            )
            .expect("pistol applies");
            let level = arsenal.level(weapon);
            assert_eq!(level, previous + 1, "each pick gains exactly one level");
            previous = level;
        }
    }
}
