use super::*;

fn app() -> App {
    let mut profile = Profile::memory(ProfileData::default());
    let run = profile.transact(|p| p.progress.reserve_run()).unwrap();
    let mut app = App::new();
    app.insert_resource(profile)
        .insert_resource(ProfileRun(Some(run)))
        .init_resource::<FrameworkConfig>()
        .init_resource::<RunStats>()
        .init_resource::<super::super::objective::RunObjective>()
        .init_resource::<super::super::replay::ReplaySession>()
        .init_resource::<crate::diagnostics::Benchmark>()
        .add_systems(Update, settle_profile);
    app
}
#[test]
fn settlement_is_once_per_run_even_after_the_in_memory_flag_is_reset() {
    let mut app = app();
    app.update();
    app.world_mut()
        .resource_mut::<super::super::objective::RunObjective>()
        .settled = false;
    app.update();
    let progress = &app.world().resource::<Profile>().data().progress;
    assert_eq!(progress.counter("runs"), 1);
    assert_eq!(progress.credits(), 35);
}
#[test]
fn benchmark_cannot_issue_rewards() {
    let mut app = app();
    app.world_mut()
        .resource_mut::<crate::diagnostics::Benchmark>()
        .0 = crate::diagnostics::Benchmark::parse("low").unwrap().0;
    app.update();
    assert_eq!(
        app.world().resource::<Profile>().data().progress.credits(),
        0
    );
}

#[test]
fn quests_purchases_and_preferences_survive_disk_reload() {
    use survivors_gameplay::metagame::MetaRequest;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("profile.json");
    let config = FrameworkConfig::default();
    let mut profile = Profile::load(Some(SaveStore::new(&path)), ProfileData::default());
    profile
        .transact(|data| {
            let run = data.progress.reserve_run()?;
            data.progress.settle(
                &config.metagame,
                run,
                &RunOutcome {
                    won: false,
                    metrics: [("kills".parse().unwrap(), 100)].into(),
                    gold: 300,
                },
            )?;
            data.quests.claim(
                &config.quests,
                &config.metagame,
                &mut data.progress,
                &"first_run".parse().unwrap(),
            )?;
            data.progress.apply(
                &config.metagame,
                &MetaRequest::Purchase("armor".parse().unwrap()),
            )?;
            data.sound = false;
            Ok(())
        })
        .unwrap();
    profile.save().unwrap();
    assert!(path.with_extension("backup.json").exists());
    let mut restored = Profile::load(Some(SaveStore::new(&path)), ProfileData::default());
    assert!(restored.writable());
    assert_eq!(restored.data().progress.credits(), 85);
    assert_eq!(restored.data().progress.rank("armor"), 1);
    assert!(!restored.data().sound);
    assert!(
        restored
            .transact(|data| data.quests.claim(
                &config.quests,
                &config.metagame,
                &mut data.progress,
                &"first_run".parse().unwrap()
            ))
            .is_err()
    );
    assert_eq!(restored.data().progress.credits(), 85);
    let build = crate::game::PlayerBuild::new(
        &config,
        &restored
            .data()
            .progress
            .snapshot(&config.metagame)
            .unwrap()
            .effects,
    )
    .unwrap();
    assert_eq!(build.stat("armor"), 4.0);
}

#[test]
fn version_three_profiles_migrate_without_resetting_progress() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("profile.json");
    let mut data = ProfileData::default();
    data.progress.grant_credits(123).unwrap();
    let mut payload = serde_json::to_value(&data).unwrap();
    payload.as_object_mut().unwrap().remove("quests");
    std::fs::write(
        &path,
        serde_json::to_vec(&serde_json::json!({
            "schema":"bevy-rouge-profile", "version":3, "payload":payload,
        }))
        .unwrap(),
    )
    .unwrap();
    let mut restored = Profile::load(Some(SaveStore::new(&path)), ProfileData::default());
    assert!(restored.writable());
    assert_eq!(restored.data().progress.credits(), 123);
    restored.save().unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(saved["version"], 4);
}
