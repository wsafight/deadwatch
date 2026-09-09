mod schema;
pub mod slots;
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
        let _ = profile.transact(|data| {
            match *request {
                PreferenceRequest::Save => {}
                PreferenceRequest::ToggleSound => data.sound = !data.sound,
                PreferenceRequest::SetLanguage(language) => data.language = language,
                PreferenceRequest::ResetBindings => data.bindings = default_bindings(),
                PreferenceRequest::Rebind(action, key) => {
                    if matches!(
                        key,
                        KeyCode::Digit1
                            | KeyCode::Digit2
                            | KeyCode::Digit3
                            | KeyCode::F2
                            | KeyCode::F3
                    ) {
                        return Err("Key reserved".into());
                    }
                    data.bindings.rebind(&action, key)?;
                }
            }
            Ok(())
        });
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
        let _ = profile.transact(|data| {
            data.quests.claim(
                &config.quests,
                &config.metagame,
                &mut data.progress,
                &request.0,
            )
        });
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
