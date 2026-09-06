mod app_state;
mod diagnostics;
mod game;
mod presentation;
mod tooling;
mod ui;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResizeConstraints, WindowResolution};
use survivors_core::SurvivorsCorePlugin;

use app_state::GameState;
use game::GamePlugin;
use presentation::PresentationPlugin;
use ui::GameUiPlugin;

fn main() -> AppExit {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match tooling::performance_command(&args).and_then(|handled| {
        if handled {
            Ok(true)
        } else {
            tooling::content_command(&args)
        }
    }) {
        Ok(true) => return AppExit::Success,
        Ok(false) => {}
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
    let (session, report, benchmark) = tooling::launch_options(&args).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2)
    });
    let benchmark_active = benchmark.0.is_some();
    let resolution = benchmark
        .0
        .map_or(WindowResolution::new(1280, 720), |workload| {
            WindowResolution::new(
                workload.physical_resolution[0],
                workload.physical_resolution[1],
            )
            .with_scale_factor_override(1.0)
        });
    let initial_state = if benchmark_active || session.active() {
        GameState::Playing
    } else {
        GameState::Menu
    };
    App::new()
        .insert_resource(session)
        .insert_resource(report)
        .insert_resource(benchmark)
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: asset_directory(),
                    watch_for_changes_override: Some(cfg!(feature = "hot-reload")),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Deadwatch".into(),
                        resolution,
                        resize_constraints: WindowResizeConstraints {
                            // Winit interprets constraints in OS logical units, even with
                            // our rendering scale override. Do not clamp physical benchmarks.
                            min_width: if benchmark_active { 1.0 } else { 720.0 },
                            min_height: if benchmark_active { 1.0 } else { 480.0 },
                            ..default()
                        },
                        present_mode: if benchmark_active {
                            PresentMode::AutoNoVsync
                        } else {
                            PresentMode::AutoVsync
                        },
                        resizable: !benchmark_active,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(0.025, 0.031, 0.033)))
        .insert_state(initial_state)
        .add_plugins((
            SurvivorsCorePlugin::default(),
            GamePlugin,
            PresentationPlugin,
            GameUiPlugin,
            diagnostics::DiagnosticsPlugin,
        ))
        .run()
}

fn asset_directory() -> String {
    let packaged_assets = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join("assets")))
        .filter(|path| path.is_dir());
    packaged_assets
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
        .to_string_lossy()
        .into_owned()
}
