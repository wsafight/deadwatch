use bevy::prelude::*;
use survivors_core::{SimulationStage, SurvivorsCorePlugin, WorldPosition};
use survivors_gameplay::{
    Player,
    pickups::{PickupPlugin, PickupSettings, collect_experience_pickups},
    weapons::move_orbiting_weapons,
};
use survivors_presentation::{WorldVisual, sync_world_transforms};
use survivors_tools::diagnostics::{CaptureControl, DiagnosticsPlugin, PerformanceReport};

fn main() {
    let mut app = App::new();
    app.insert_resource(PerformanceReport::with_output(None, "independent-host"))
        .add_plugins((
            MinimalPlugins,
            SurvivorsCorePlugin::default(),
            PickupPlugin,
            DiagnosticsPlugin,
        ))
        .insert_resource(CaptureControl {
            frame_active: true,
            tick_active: true,
            ..default()
        })
        .insert_resource(PickupSettings {
            collect_radius: 25.0,
            ..default()
        })
        .add_systems(
            FixedUpdate,
            move_orbiting_weapons.in_set(SimulationStage::Move),
        )
        .add_systems(
            FixedUpdate,
            collect_experience_pickups.in_set(SimulationStage::Resolve),
        )
        .add_systems(PostUpdate, sync_world_transforms);
    app.world_mut().spawn((
        Player,
        WorldPosition::default(),
        WorldVisual::at_height(0.0),
        Transform::default(),
    ));
    // Compile fixture only: no window, renderer, tests or application execution.
}
