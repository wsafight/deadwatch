use super::*;
use survivors_core::SimulationStage as Stage;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PickupSet {
    Budget,
    Attract,
    Consolidate,
    Healing,
    Experience,
    Gold,
    Consume,
}
pub(super) fn configure(app: &mut App) {
    app.configure_sets(FixedUpdate, PickupSet::Budget.in_set(Stage::Prepare))
        .configure_sets(FixedUpdate, PickupSet::Attract.in_set(Stage::Move))
        .configure_sets(
            FixedUpdate,
            (
                PickupSet::Consolidate,
                PickupSet::Healing,
                PickupSet::Experience,
                PickupSet::Gold,
                PickupSet::Consume,
            )
                .chain()
                .in_set(Stage::Resolve),
        );
}

/// Optional default composition. Gate the core simulation stages with the host's state.
/// Do not also register the same pickup systems manually.
pub struct PickupSystemsPlugin;
impl Plugin for PickupSystemsPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<PickupPlugin>() {
            app.add_plugins(PickupPlugin);
        }
        app.add_systems(
            FixedUpdate,
            (
                enforce_pickup_budgets.in_set(PickupSet::Budget),
                attract_experience.in_set(PickupSet::Attract),
                consolidate_experience.in_set(PickupSet::Consolidate),
                collect_healing_pickups.in_set(PickupSet::Healing),
                collect_experience_pickups.in_set(PickupSet::Experience),
                collect_gold_pickups.in_set(PickupSet::Gold),
            ),
        );
    }
}
