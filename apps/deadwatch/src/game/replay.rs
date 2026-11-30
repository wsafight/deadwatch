use super::{authoring::Content, input::InputFrame, profile::ProfileData, *};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use survivors_core::{
    Checkpoint, CheckpointAction, ReplayCursor, ReplayTape, SaveSchema, SaveStore,
};
use survivors_gameplay::builds::ChooseUpgrade;
mod snapshot;
use snapshot::{Snapshot, SnapshotSource};

const FRAME_LIMIT: usize = 108_000;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayMetadata {
    pub build: String,
    pub content: Content,
    pub profile: ProfileData,
    pub choices: Vec<(usize, UpgradeKind)>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recording(pub ReplayTape<[f32; 2], ReplayMetadata>);
impl SaveSchema for Recording {
    const ID: &'static str = "bevy-rouge-replay";
    const VERSION: u32 = 2;
    fn validate(&self) -> Result<(), String> {
        self.0.metadata.content.validate()?;
        self.0.metadata.profile.validate()?;
        self.0
            .metadata
            .profile
            .progress
            .validate_catalog(&self.0.metadata.content.framework.metagame)?;
        self.0.validate_checkpoints().map_err(str::to_owned)?;
        if self.0.frames.len() > FRAME_LIMIT
            || self.0.frames.iter().any(|frame| {
                !frame.iter().all(|v| v.is_finite())
                    || Vec2::from_array(*frame).length_squared() > 1.001
            })
            || self.0.metadata.choices.len() > FRAME_LIMIT
        {
            return Err("invalid replay input".into());
        }
        let mut previous = 0;
        for (tick, kind) in &self.0.metadata.choices {
            if *tick < previous
                || *tick > self.0.frames.len()
                || match kind {
                    UpgradeKind::Weapon(id) => {
                        self.0.metadata.content.weapons.find(id.as_str()).is_none()
                    }
                    UpgradeKind::Passive(id) => self
                        .0
                        .metadata
                        .content
                        .framework
                        .builds
                        .upgrade(id.as_str())
                        .is_none(),
                    UpgradeKind::Augment { id, .. } => self
                        .0
                        .metadata
                        .content
                        .framework
                        .augments
                        .get(id.as_str())
                        .is_none(),
                }
            {
                return Err("invalid replay upgrade".into());
            }
            previous = *tick;
        }
        Ok(())
    }
}
#[derive(Resource, Default)]
pub struct ReplaySession {
    pub replay: Option<Recording>,
    pub capture: Option<Recording>,
    pub output: Option<PathBuf>,
    pub error: Option<String>,
    pub finished: bool,
    saved: bool,
    cursor: ReplayCursor,
    snapshot: Snapshot,
}
impl ReplaySession {
    pub fn record(path: PathBuf) -> Self {
        Self {
            output: Some(path),
            ..default()
        }
    }
    pub fn load(path: PathBuf) -> Result<Self, String> {
        let recording = SaveStore::<Recording>::new(path)
            .load()
            .map_err(|e| e.to_string())?
            .value;
        if recording.0.metadata.build != env!("REPLAY_BUILD_ID") {
            return Err("Replay requires its original build, target and profile".into());
        }
        if recording.0.frames.is_empty() {
            return Err("Replay has no frames".into());
        }
        Ok(Self {
            replay: Some(recording),
            ..default()
        })
    }
    pub fn active(&self) -> bool {
        self.replay.is_some() || self.output.is_some()
    }
    pub fn save(&mut self) {
        if self.saved || self.error.is_some() {
            return;
        }
        if let Some(capture) = &mut self.capture
            && self.cursor.needs_final_checkpoint(&capture.0.checkpoints)
        {
            match self.snapshot.digest() {
                Ok(digest) => capture.0.checkpoints.push(Checkpoint {
                    tick: self.cursor.tick(),
                    digest,
                }),
                Err(error) => {
                    self.error = Some(error.to_string());
                    return;
                }
            }
        }
        if let (Some(path), Some(capture)) = (&self.output, &self.capture) {
            match SaveStore::new(path).save(capture) {
                Ok(()) => {
                    self.saved = true;
                    info!("Recording saved: {}", path.display());
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
    }
    pub fn tick(&self) -> usize {
        self.cursor.tick()
    }
}
pub fn begin_run(
    players: Query<(), With<Player>>,
    mut session: ResMut<ReplaySession>,
    mut config: ResMut<GameplayConfig>,
    mut catalog: ResMut<WeaponCatalog>,
    mut framework: ResMut<framework::FrameworkConfig>,
    profile: Res<profile::Profile>,
    mut ids: ResMut<identity::RunIds>,
) {
    if !players.is_empty() {
        return;
    }
    ids.reset();
    session.cursor.reset();
    session.finished = false;
    session.saved = false;
    session.error = None;
    if let Some(recording) = &session.replay {
        *config = recording.0.metadata.content.gameplay.clone();
        *catalog = recording.0.metadata.content.weapons.clone();
        *framework = recording.0.metadata.content.framework.clone();
    } else if session.output.is_some() {
        session.capture = Some(Recording(ReplayTape::new(ReplayMetadata {
            build: env!("REPLAY_BUILD_ID").into(),
            content: Content {
                gameplay: config.clone(),
                weapons: catalog.clone(),
                framework: framework.clone(),
            },
            profile: profile.data().clone(),
            choices: Vec::new(),
        })));
    }
}
pub fn before_step(
    mut session: ResMut<ReplaySession>,
    mut input: ResMut<InputFrame>,
    config: Res<GameplayConfig>,
    catalog: Res<WeaponCatalog>,
    framework: Res<framework::FrameworkConfig>,
) {
    if !session.active() || session.error.is_some() {
        return;
    }
    if let Some(recording) = &session.replay {
        if let Some(frame) = session.cursor.playback_frame(&recording.0) {
            input.movement = Vec2::from_array(*frame);
        }
    } else if let Some(recording) = &mut session.capture {
        if (config.is_changed() && recording.0.metadata.content.gameplay != *config)
            || (catalog.is_changed() && recording.0.metadata.content.weapons != *catalog)
            || (framework.is_changed() && recording.0.metadata.content.framework != *framework)
        {
            session.error = Some("Recording invalidated by a content change".into());
            return;
        }
        if let Err(error) = recording.0.record(input.movement.to_array(), FRAME_LIMIT) {
            session.error = Some(error.into());
        }
    }
}
pub fn drive_upgrade(
    state: Res<State<crate::app_state::GameState>>,
    mut session: ResMut<ReplaySession>,
    mut requests: MessageWriter<ChooseUpgrade>,
    choices: Res<UpgradeChoices>,
) {
    if *state.get() != crate::app_state::GameState::LevelUp {
        return;
    }
    let Some(recording) = &session.replay else {
        return;
    };
    if session.error.is_some() {
        return;
    }
    let kind = match session
        .cursor
        .expected_choice(&recording.0.metadata.choices)
        .cloned()
    {
        Ok(kind) => kind,
        Err(error) => {
            session.error = Some(error.into());
            return;
        }
    };
    if !choices.options().contains(&kind) {
        session.error = Some(format!(
            "Replay upgrade mismatch at tick {}",
            session.cursor.tick()
        ));
        return;
    }
    requests.write(ChooseUpgrade {
        revision: choices.revision(),
        choice: kind,
    });
    if let Err(error) = session.cursor.accept_choice() {
        session.error = Some(error.into());
    }
}
pub fn save_terminal(mut session: ResMut<ReplaySession>) {
    session.save();
}
pub fn save_on_exit(mut exit: MessageReader<AppExit>, mut session: ResMut<ReplaySession>) {
    if exit.read().next().is_some() {
        session.save();
    }
}

pub fn after_step(
    mut session: ResMut<ReplaySession>,
    source: SnapshotSource,
    mut next: ResMut<NextState<crate::app_state::GameState>>,
) {
    if !session.active() || session.error.is_some() {
        return;
    }
    let recording = session.capture.is_some();
    let step = {
        let ReplaySession { cursor, replay, .. } = &mut *session;
        let playback = replay.as_ref();
        let playback = playback
            .map(|recording| (recording.0.frames.len(), recording.0.checkpoints.as_slice()));
        cursor.advance(playback, recording)
    };
    let step = match step {
        Ok(step) => step,
        Err(error) => {
            session.error = Some(error.into());
            return;
        }
    };
    if recording || !matches!(step.checkpoint, CheckpointAction::None) {
        source.capture(&mut session.snapshot);
    }
    if !matches!(step.checkpoint, CheckpointAction::None) {
        let digest = match session.snapshot.digest() {
            Ok(digest) => digest,
            Err(error) => {
                session.error = Some(error.to_string());
                return;
            }
        };
        if let CheckpointAction::Verify(expected) = step.checkpoint {
            if expected != digest {
                session.error = Some(format!(
                    "Replay diverged at tick {}: expected {expected}, actual {digest}",
                    step.tick
                ));
                next.set(crate::app_state::GameState::Paused);
            }
        } else if let Some(capture) = &mut session.capture {
            capture.0.checkpoints.push(Checkpoint {
                tick: step.tick,
                digest,
            });
        }
    }
    if step.finished {
        session.finished = true;
        if matches!(*next, NextState::Unchanged) {
            next.set(crate::app_state::GameState::Paused);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_recording() -> Recording {
        let mut tape = ReplayTape::new(ReplayMetadata {
            build: env!("REPLAY_BUILD_ID").into(),
            content: Content {
                gameplay: GameplayConfig::default(),
                weapons: WeaponCatalog::default(),
                framework: framework::FrameworkConfig::default(),
            },
            profile: ProfileData::default(),
            choices: Vec::new(),
        });
        tape.frames = vec![[0.0, 0.0]; 4];
        Recording(tape)
    }

    fn id(value: &str) -> survivors_gameplay::content::ContentId {
        value.parse().unwrap()
    }

    #[test]
    fn valid_recording_passes_validation() {
        let mut recording = valid_recording();
        recording.0.metadata.choices = vec![
            (2, UpgradeKind::Weapon(id("pistol"))),
            (3, UpgradeKind::Passive(id("power"))),
        ];
        recording.validate().unwrap();
    }

    #[test]
    fn validation_rejects_non_finite_and_oversized_frames() {
        for frame in [
            [f32::NAN, 0.0],
            [f32::INFINITY, 0.0],
            [f32::NEG_INFINITY, 1.0],
            [0.75, 0.75], // length 1.06 exceeds the unit stick
        ] {
            let mut recording = valid_recording();
            recording.0.frames[1] = frame;
            assert!(
                recording.validate().is_err(),
                "frame {frame:?} must be rejected"
            );
        }
    }

    #[test]
    fn validation_accepts_boundary_length_frames() {
        let mut recording = valid_recording();
        recording.0.frames[0] = [1.0, 0.0];
        recording.0.frames[1] = [-1.0, 0.0];
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        recording.0.frames[2] = [diagonal, diagonal];
        recording.validate().unwrap();
    }

    #[test]
    fn validation_rejects_unknown_upgrade_and_unordered_choice_ticks() {
        let mut recording = valid_recording();
        recording.0.metadata.choices = vec![(2, UpgradeKind::Weapon(id("not-a-weapon")))];
        assert!(recording.validate().is_err());

        let mut recording = valid_recording();
        recording.0.metadata.choices = vec![
            (3, UpgradeKind::Weapon(id("pistol"))),
            (2, UpgradeKind::Weapon(id("pistol"))),
        ];
        assert!(recording.validate().is_err());

        let mut recording = valid_recording();
        recording.0.metadata.choices = vec![(99, UpgradeKind::Weapon(id("pistol")))];
        assert!(recording.validate().is_err());
    }

    #[test]
    fn validation_rejects_corrupt_checkpoints() {
        let mut recording = valid_recording();
        recording.0.checkpoints.push(survivors_core::Checkpoint {
            tick: 2,
            digest: "not-hex".repeat(8),
        });
        assert!(recording.validate().is_err());

        let mut recording = valid_recording();
        recording.0.checkpoints.push(survivors_core::Checkpoint {
            tick: 99,
            digest: "a".repeat(64),
        });
        assert!(recording.validate().is_err());
    }

    #[test]
    fn load_round_trips_a_valid_recording_and_rejects_empty_frames() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("run.replay");
        SaveStore::<Recording>::new(path.clone())
            .save(&valid_recording())
            .unwrap();
        let session = ReplaySession::load(path.clone()).unwrap();
        assert!(session.active());
        assert!(!session.finished);

        let mut empty = valid_recording();
        empty.0.frames.clear();
        SaveStore::<Recording>::new(path.clone())
            .save(&empty)
            .unwrap();
        let Err(error) = ReplaySession::load(path) else {
            panic!("empty replay must be rejected");
        };
        assert!(error.contains("no frames"));
    }

    #[test]
    fn load_rejects_missing_and_corrupt_files_without_panicking() {
        let dir = tempfile::tempdir().unwrap();
        assert!(ReplaySession::load(dir.path().join("missing.replay")).is_err());
        let path = dir.path().join("corrupt.replay");
        std::fs::write(&path, b"\xff\xfe not json at all").unwrap();
        assert!(ReplaySession::load(path).is_err());
    }

    #[test]
    fn playback_drives_input_frames_while_recording_captures_them() {
        fn harness() -> App {
            let mut app = App::new();
            app.init_resource::<InputFrame>()
                .init_resource::<GameplayConfig>()
                .init_resource::<WeaponCatalog>()
                .init_resource::<framework::FrameworkConfig>()
                .init_resource::<ReplaySession>()
                .add_systems(Update, before_step);
            app
        }

        let mut playback = harness();
        let mut recording = valid_recording();
        recording.0.frames = vec![[0.5, -0.5], [0.25, 0.0]];
        playback.world_mut().resource_mut::<ReplaySession>().replay = Some(recording);
        playback.update();
        assert_eq!(
            playback.world().resource::<InputFrame>().movement,
            Vec2::new(0.5, -0.5)
        );

        let mut capture = harness();
        {
            let mut session = capture.world_mut().resource_mut::<ReplaySession>();
            session.capture = Some(valid_recording());
            // Recording sessions are only active with an output path.
            session.output = Some(std::path::PathBuf::from("unused.replay"));
        }
        capture
            .world_mut()
            .resource_mut::<ReplaySession>()
            .capture
            .as_mut()
            .unwrap()
            .0
            .frames
            .clear();
        capture.world_mut().resource_mut::<InputFrame>().movement = Vec2::new(0.0, 1.0);
        capture.update();
        let captured = &capture
            .world()
            .resource::<ReplaySession>()
            .capture
            .as_ref()
            .unwrap()
            .0
            .frames;
        assert_eq!(captured, &vec![[0.0, 1.0]]);
    }

    fn upgrade_harness(replay: Recording, options: Vec<UpgradeKind>) -> App {
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(crate::app_state::GameState::LevelUp)
            .init_resource::<UpgradeChoices>()
            .init_resource::<RunRng>()
            .insert_resource(ReplaySession {
                replay: Some(replay),
                ..default()
            })
            .add_message::<ChooseUpgrade>()
            .add_systems(Update, drive_upgrade);
        app.world_mut()
            .resource_mut::<UpgradeChoices>()
            .roll_with_guaranteed(options.clone(), options.first().cloned(), options.len(), &mut RunRng::default())
            .unwrap();
        app
    }

    #[test]
    fn drive_upgrade_requests_the_replayed_choice() {
        let mut replay = valid_recording();
        let choice = UpgradeKind::Weapon(id("pistol"));
        replay.0.metadata.choices = vec![(0, choice.clone())];
        let mut app = upgrade_harness(replay, vec![choice.clone()]);
        app.update();
        let requests: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<ChooseUpgrade>>()
            .drain()
            .collect();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].choice, choice);
        assert!(app.world().resource::<ReplaySession>().error.is_none());
    }

    #[test]
    fn drive_upgrade_mismatch_sets_an_error_instead_of_choosing() {
        let mut replay = valid_recording();
        replay.0.metadata.choices = vec![(0, UpgradeKind::Weapon(id("pistol")))];
        let mut app = upgrade_harness(replay, vec![UpgradeKind::Weapon(id("blades"))]);
        app.update();
        assert!(app.world().resource::<Messages<ChooseUpgrade>>().is_empty());
        assert!(app.world().resource::<ReplaySession>().error.is_some());
    }

    #[test]
    fn recording_stops_with_an_error_at_the_frame_limit() {
        let mut tape = ReplayTape::new(());
        for _ in 0..FRAME_LIMIT {
            tape.record([0.0, 0.0], FRAME_LIMIT).unwrap();
        }
        assert!(tape.record([0.0, 0.0], FRAME_LIMIT).is_err());
    }

    #[test]
    fn saving_between_checkpoints_captures_the_last_tick_once() {
        let mut session = ReplaySession {
            capture: Some(Recording(ReplayTape::new(ReplayMetadata {
                build: env!("REPLAY_BUILD_ID").into(),
                content: Content {
                    gameplay: GameplayConfig::default(),
                    weapons: WeaponCatalog::default(),
                    framework: framework::FrameworkConfig::default(),
                },
                profile: ProfileData::default(),
                choices: Vec::new(),
            }))),
            ..default()
        };
        for _ in 0..7 {
            session.cursor.advance(None, false).unwrap();
        }
        session
            .capture
            .as_mut()
            .unwrap()
            .0
            .frames
            .resize(7, [0.0; 2]);
        // No output path: exercise checkpoint finalization without filesystem writes.
        session.save();
        session.save();
        let capture = &session.capture.as_ref().unwrap().0;
        assert_eq!(capture.checkpoints.len(), 1);
        assert_eq!(capture.checkpoints[0].tick, 7);
        assert_eq!(
            capture.checkpoints[0].digest,
            session.snapshot.digest().unwrap()
        );
    }
}
