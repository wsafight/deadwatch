use super::*;
use bevy::{render::renderer::RenderAdapterInfo, window::PrimaryWindow};

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    config: Res<GameplayConfig>,
    catalog: Res<WeaponCatalog>,
    framework: Res<crate::game::framework::FrameworkConfig>,
    benchmark: Res<Benchmark>,
    windows: Query<Ref<Window>, With<PrimaryWindow>>,
    adapter: Option<Res<RenderAdapterInfo>>,
    fixed: Res<Time<Fixed>>,
    mut report: ResMut<PerformanceReport>,
) {
    if report.output.is_none() {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let resolution = [window.physical_width(), window.physical_height()];
    let fixed_hz = 1.0 / fixed.timestep().as_secs_f64();
    if !config.is_changed()
        && !catalog.is_changed()
        && !framework.is_changed()
        && !benchmark.is_changed()
        && report.environment().resolution == resolution
        && report.environment().fixed_hz == fixed_hz
        && !adapter.as_ref().is_some_and(|a| a.is_added())
    {
        return;
    }
    let mut environment = report.environment().clone();
    if let Some(workload) = benchmark.0
        && let Err(error) = workload.verify_resolution(resolution)
    {
        report.error = Some(error.into());
    }
    environment.resolution = resolution;
    environment.fixed_hz = fixed_hz;
    environment.workload = benchmark.0.map_or_else(
        || "interactive".into(),
        |workload| {
            workload
                .identity("deadwatch-v2")
                .expect("validated workload")
        },
    );
    if let Some(adapter) = adapter {
        environment.gpu = adapter.name.clone();
        environment.backend = format!("{:?}", adapter.backend);
    }
    if config.is_changed()
        || catalog.is_changed()
        || framework.is_changed()
        || environment.content_revision.is_empty()
    {
        match survivors_core::checksum(&(&*config, &*catalog, &*framework)) {
            Ok(checksum) => {
                environment.content_revision = format!("{checksum}:{}", env!("CAPTURE_ASSET_ID"))
            }
            Err(error) => {
                report.error = Some(error.to_string());
                return;
            }
        }
    }
    if let Err(error) = report.configure_environment(environment) {
        warn!("{error}");
    }
}
