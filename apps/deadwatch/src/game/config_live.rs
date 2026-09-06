use super::GameplayConfig;

impl GameplayConfig {
    pub fn apply_live_values(&mut self, next: &Self) {
        self.player.speed = next.player.speed;
        self.player.contact_invulnerability = next.player.contact_invulnerability;
        self.pickup = next.pickup.clone();
        self.pickup_budget = next.pickup_budget.clone();
        self.spawning = next.spawning.clone();
        self.spatial_cell_size = next.spatial_cell_size;
        let base_radius = self.enemies.base_radius;
        let scales = [
            self.enemies.walker.scale,
            self.enemies.brute.scale,
            self.enemies.hunter.scale,
        ];
        self.enemies = next.enemies.clone();
        self.enemies.base_radius = base_radius;
        self.enemies.walker.scale = scales[0];
        self.enemies.brute.scale = scales[1];
        self.enemies.hunter.scale = scales[2];
    }
}
