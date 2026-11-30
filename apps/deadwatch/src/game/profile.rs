mod prefs;
mod schema;
pub mod slots;
pub use prefs::ClientSettings;
#[cfg(test)]
mod tests;
use super::{
    Player, RunStats,
    framework::FrameworkConfig,
    input::{Action, default_bindings},
};
use bevy::prelude::*;
pub use schema::{Language, ProfileData};
#[cfg(test)]
use survivors_core::SaveStore;
use survivors_gameplay::metagame::MetaView;
use survivors_gameplay::metagame::{MetaRequest, MetaResponse, RunOutcome, StoredProfile};

pub type Profile = StoredProfile<ProfileData>;

#[derive(Resource, Default)]
pub struct ProfileRun(pub Option<u64>);

// Reserved for in-game functions (weapon slots, diagnostics); never bindable to actions.
const RESERVED_KEYS: [KeyCode; 5] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::F2,
    KeyCode::F3,
];

#[derive(Message, Clone)]
pub enum PreferenceRequest {
    Save,
    ToggleSound,
    SetLanguage(Language),
    ResetBindings,
    Rebind(Action, KeyCode),
}

pub fn refresh_view(
    profile: Res<Profile>,
    config: Res<FrameworkConfig>,
    mut view: ResMut<MetaView>,
) {
    if profile.is_changed() || config.is_changed() {
        *view = MetaView::new(&profile.data().progress, &config.metagame);
    }
}

pub fn prepare_profile(
    players: Query<(), With<Player>>,
    mut profile: ResMut<Profile>,
    mut run: ResMut<ProfileRun>,
    session: Res<super::replay::ReplaySession>,
    benchmark: Res<crate::diagnostics::Benchmark>,
    mut next: ResMut<NextState<crate::app_state::GameState>>,
) {
    if !players.is_empty() {
        return;
    }
    run.0 = None;
    if session.replay.is_none() && benchmark.0.is_none() {
        run.0 = profile.transact(|data| data.progress.reserve_run()).ok();
        if run.0.is_none() {
            next.set(crate::app_state::GameState::Menu);
        }
    }
}

pub fn ready_to_play(
    run: Res<ProfileRun>,
    session: Res<super::replay::ReplaySession>,
    benchmark: Res<crate::diagnostics::Benchmark>,
) -> bool {
    run.0.is_some() || session.replay.is_some() || benchmark.0.is_some()
}

#[allow(clippy::too_many_arguments)]
pub fn handle_requests(
    mut requests: MessageReader<MetaRequest>,
    mut responses: MessageWriter<MetaResponse>,
    mut preferences: MessageReader<PreferenceRequest>,
    state: Res<State<crate::app_state::GameState>>,
    config: Res<FrameworkConfig>,
    mut profile: ResMut<Profile>,
    mut settings: ResMut<ClientSettings>,
    session: Res<super::replay::ReplaySession>,
    benchmark: Res<crate::diagnostics::Benchmark>,
) {
    let allowed =
        state.get().permits_profile_changes() && session.replay.is_none() && benchmark.0.is_none();
    for request in requests.read() {
        let result = if allowed {
            profile.transact(|data| data.progress.apply(&config.metagame, request))
        } else {
            Err("profile changes are unavailable during active play".into())
        };
        responses.write(MetaResponse {
            request: request.clone(),
            result,
        });
    }
    for request in preferences.read() {
        if !allowed {
            continue;
        }
        match *request {
            PreferenceRequest::Save => {
                if let Err(error) = profile.save() {
                    warn!("profile save failed: {error}");
                }
            }
            PreferenceRequest::ToggleSound
            | PreferenceRequest::SetLanguage(_)
            | PreferenceRequest::ResetBindings
            | PreferenceRequest::Rebind(_, _) => {
                match *request {
                    PreferenceRequest::ToggleSound => settings.sound = !settings.sound,
                    PreferenceRequest::SetLanguage(language) => settings.language = language,
                    PreferenceRequest::ResetBindings => settings.bindings = default_bindings(),
                    PreferenceRequest::Rebind(action, key) => {
                        if RESERVED_KEYS.contains(&key) {
                            continue;
                        }
                        if settings.bindings.rebind(&action, key).is_err() {
                            continue;
                        }
                    }
                    PreferenceRequest::Save => {}
                }
                profile.patch_local(|data| settings.push(data));
                if let Err(error) = settings.save() {
                    warn!("settings save failed: {error}");
                }
            }
        }
    }
}

pub fn handle_quests(
    mut requests: MessageReader<survivors_gameplay::quests::ClaimQuest>,
    state: Res<State<crate::app_state::GameState>>,
    config: Res<FrameworkConfig>,
    mut profile: ResMut<Profile>,
    session: Res<super::replay::ReplaySession>,
    benchmark: Res<crate::diagnostics::Benchmark>,
) {
    for request in requests.read() {
        if !state.get().permits_profile_changes()
            || session.replay.is_some()
            || benchmark.0.is_some()
        {
            continue;
        }
        if let Err(error) = profile.transact(|data| {
            data.quests.claim(
                &config.quests,
                &config.metagame,
                &mut data.progress,
                &request.0,
            )
        }) {
            warn!("quest claim failed: {error}");
        }
    }
}

pub fn settle_profile(
    mut profile: ResMut<Profile>,
    stats: Res<RunStats>,
    mut objective: ResMut<super::objective::RunObjective>,
    run: Res<ProfileRun>,
    config: Res<FrameworkConfig>,
    session: Res<super::replay::ReplaySession>,
    benchmark: Res<crate::diagnostics::Benchmark>,
) {
    if objective.settled || session.replay.is_some() || benchmark.0.is_some() {
        return;
    }
    let Some(receipt) = run.0 else {
        return;
    };
    let outcome = RunOutcome {
        won: objective.won,
        metrics: [(
            config.metagame.rewards.metric.clone(),
            u64::from(stats.kills),
        )]
        .into(),
        gold: stats.gold,
    };
    if profile
        .transact(|data| data.progress.settle(&config.metagame, receipt, &outcome))
        .is_ok()
    {
        objective.settled = true;
    }
}

/// Automatically settles any earned gold/kills from an in-progress run and flushes
/// both client settings and the active profile slot when the application exits.
#[allow(clippy::too_many_arguments)]
pub fn save_on_exit(
    mut exits: MessageReader<AppExit>,
    state: Res<State<crate::app_state::GameState>>,
    mut profile: ResMut<Profile>,
    settings: Res<ClientSettings>,
    stats: Res<RunStats>,
    mut objective: ResMut<super::objective::RunObjective>,
    run: Res<ProfileRun>,
    config: Res<FrameworkConfig>,
    session: Res<super::replay::ReplaySession>,
    benchmark: Res<crate::diagnostics::Benchmark>,
) {
    if exits.read().next().is_none() {
        return;
    }
    if let Err(error) = settings.save() {
        warn!("exit settings save failed: {error}");
    }
    if session.replay.is_some() || benchmark.0.is_some() || !profile.writable() {
        return;
    }
    if *state.get() != crate::app_state::GameState::Menu
        && !objective.settled
        && (stats.gold > 0 || stats.kills > 0)
        && let Some(receipt) = run.0
    {
        let outcome = RunOutcome {
            won: objective.won,
            metrics: [(
                config.metagame.rewards.metric.clone(),
                u64::from(stats.kills),
            )]
            .into(),
            gold: stats.gold,
        };
        if profile
            .transact(|data| data.progress.settle(&config.metagame, receipt, &outcome))
            .is_ok()
        {
            objective.settled = true;
            return;
        }
    }
    if let Err(error) = profile.save() {
        warn!("exit profile save failed: {error}");
    }
}
