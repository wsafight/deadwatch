use super::super::{GameplayConfig, PlayerBuild, RunStats};
use bevy::prelude::*;
use survivors_gameplay::pickups::{HealingCollected, PickupSettings};
pub use survivors_gameplay::pickups::{
    attract_experience, collect_experience_pickups, collect_healing_pickups,
    consolidate_experience, enforce_pickup_budgets,
};

pub fn sync_pickup_settings(
    config: Res<GameplayConfig>,
    build: Res<PlayerBuild>,
    mut settings: ResMut<PickupSettings>,
) {
    if !config.is_changed() && !build.is_changed() {
        return;
    }
    let bonus = build.stat("pickup");
    settings.set_if_neq(PickupSettings {
        gems: config.pickup_budget.gems,
        healing: config.pickup_budget.healing,
        golds: config.pickup_budget.golds,
        lifetime: config.pickup_budget.lifetime,
        collect_radius: config.pickup.collect_radius + bonus,
        magnet_radius: config.pickup.magnet_radius + bonus,
        gem_speed: config.pickup.gem_speed,
        heal_collect_radius: config.pickup.heal_collect_radius,
    });
}
pub fn record_healing(mut events: MessageReader<HealingCollected>, mut stats: ResMut<RunStats>) {
    for event in events.read() {
        stats.healing_received += event.amount;
    }
}
