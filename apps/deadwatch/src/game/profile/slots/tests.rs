use super::*;
use bevy::state::app::StatesPlugin;
use survivors_gameplay::session::{SessionPlugin, SessionSet};

fn app(dir: &std::path::Path) -> App {
    let config = FrameworkConfig::default();
    let slots = ProfileSlots::new([dir.join("profile.json"), dir.join("profile-2.json")]).unwrap();
    let profile = slots
        .open(0, ProfileData::for_catalog(&config.metagame))
        .unwrap();
    let entries = slots.inspect();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SessionPlugin))
        .insert_state(GameState::Menu)
        .insert_resource(config)
        .insert_resource(profile)
        .insert_resource(crate::game::profile::ClientSettings::default())
        .insert_resource(ProfileSelection {
            slots: Some(slots),
            selected: 0,
            entries,
            error: None,
        })
        .init_resource::<crate::game::replay::ReplaySession>()
        .init_resource::<crate::diagnostics::Benchmark>()
        .add_message::<ProfileSlotRequest>()
        .add_systems(PreUpdate, handle.before(SessionSet::Control));
    app.update();
    app
}

#[test]
fn selection_is_read_only_and_locked_after_start() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    app.world_mut().write_message(ProfileSlotRequest::Select(1));
    app.update();
    assert_eq!(app.world().resource::<ProfileSelection>().selected, 1);
    assert!(!dir.path().join("profile-2.json").exists());
    app.world_mut().write_message(ProfileSlotRequest::Start);
    app.world_mut().write_message(ProfileSlotRequest::Select(0));
    app.update();
    assert_eq!(
        *app.world().resource::<State<GameState>>().get(),
        GameState::Playing
    );
    assert_eq!(app.world().resource::<ProfileSelection>().selected, 1);
    app.world_mut().write_message(ProfileSlotRequest::Select(0));
    app.update();
    assert_eq!(app.world().resource::<ProfileSelection>().selected, 1);
}

#[test]
fn switching_slots_keeps_device_language() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    app.world_mut()
        .resource_mut::<crate::game::profile::ClientSettings>()
        .language = crate::game::profile::Language::Chinese;
    app.world_mut()
        .resource_mut::<Profile>()
        .patch_local(|data| data.language = crate::game::profile::Language::Chinese);
    app.world_mut().write_message(ProfileSlotRequest::Select(1));
    app.update();
    assert_eq!(
        app.world().resource::<Profile>().data().language,
        crate::game::profile::Language::Chinese
    );
    assert_eq!(app.world().resource::<ProfileSelection>().selected, 1);
}

#[test]
fn switching_reloads_from_disk_and_invalid_slots_cannot_start() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let path = dir.path().join("profile-2.json");
    std::fs::write(&path, b"invalid").unwrap();
    app.world_mut().write_message(ProfileSlotRequest::Select(1));
    app.update();
    assert!(!app.world().resource::<Profile>().writable());
    app.world_mut().write_message(ProfileSlotRequest::Start);
    app.update();
    assert_eq!(
        *app.world().resource::<State<GameState>>().get(),
        GameState::Menu
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"invalid");
    app.world_mut().write_message(ProfileSlotRequest::Select(0));
    app.update();
    assert!(app.world().resource::<Profile>().writable());
    assert!(app.world().resource::<ProfileSelection>().error.is_none());
}
