use super::PerformanceReport;
use bevy::{platform::time::Instant, prelude::*};
use survivors_core::SimulationStage as Stage;

pub(super) fn register(app: &mut App) {
    app.add_systems(
        FixedUpdate,
        (
            mark::<1>.after(Stage::Prepare).before(Stage::Move),
            mark::<2>.after(Stage::Move).before(Stage::Index),
            mark::<3>.after(Stage::Index).before(Stage::Attack),
            mark::<4>.after(Stage::Attack).before(Stage::Resolve),
            mark::<5>.after(Stage::Resolve).before(Stage::Cleanup),
        ),
    );
}
fn mark<const NEXT: usize>(mut report: ResMut<PerformanceReport>) {
    if report.stage_started.is_none() {
        return;
    }
    let now = Instant::now();
    finish_stage(&mut report, now);
    report.stage_started = Some((NEXT, now));
}
pub(super) fn finish_stage(report: &mut PerformanceReport, now: Instant) {
    if let Some((stage, started)) = report.stage_started.take() {
        report.stages[stage].push((now - started).as_secs_f64() * 1000.0);
    }
}
