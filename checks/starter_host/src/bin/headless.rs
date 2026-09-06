use bevy::prelude::*;
use survivors_starter_host::{Session, StarterGamePlugin};
fn main() {
    App::new()
        .add_plugins((MinimalPlugins, StarterGamePlugin))
        .insert_resource(Session {
            automatic: true,
            ..default()
        })
        .add_systems(
            FixedUpdate,
            finish.after(survivors_core::SimulationStage::Cleanup),
        )
        .run();
}
fn finish(session: Res<Session>, mut exit: MessageWriter<AppExit>) {
    if session.seconds >= 2.0 {
        exit.write(AppExit::Success);
    }
}
