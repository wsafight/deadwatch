use super::*;
use bevy::state::app::StatesPlugin;

fn app() -> App {
    let (_, selection, _) = crate::game::profile::slots::load(&FrameworkConfig::default());
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_state(GameState::Menu)
        .insert_resource(Profile::memory(crate::game::profile::ProfileData::default()))
        .insert_resource(selection)
        .init_resource::<MenuView>()
        .init_resource::<SettingsOpen>()
        .init_resource::<CampTab>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_message::<ProfileSlotRequest>()
        .add_message::<SessionRequest>()
        .add_message::<AppExit>()
        .add_systems(Update, handle);
    app
}

#[test]
fn window_activation_input_cannot_start_a_run() {
    let mut app = app();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Enter);
    app.update();
    assert!(
        app.world()
            .resource::<Messages<ProfileSlotRequest>>()
            .is_empty()
    );
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Enter);
    app.update();
    assert_eq!(
        app.world().resource::<Messages<ProfileSlotRequest>>().len(),
        1
    );
}

#[test]
fn settings_modal_blocks_menu_activation() {
    let mut app = app();
    app.update();
    app.world_mut().resource_mut::<SettingsOpen>().0 = true;
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Enter);
    app.update();
    assert!(
        app.world()
            .resource::<Messages<ProfileSlotRequest>>()
            .is_empty()
    );
}

#[test]
fn start_action_opens_camp_hall_when_available() {
    let mut app = app();
    app.init_resource::<crate::ui::camp_hall::CampHallOpen>();
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Enter);
    app.update();
    assert!(app.world().resource::<crate::ui::camp_hall::CampHallOpen>().0);
    assert!(
        app.world()
            .resource::<Messages<ProfileSlotRequest>>()
            .is_empty()
    );
}
