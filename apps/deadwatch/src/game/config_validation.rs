use super::GameplayConfig;

impl survivors_core::ConfigData for GameplayConfig {
    fn validate(&self) -> Result<(), String> {
        GameplayConfig::validate(self)
    }
}

impl GameplayConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !self.max_enemy_radius().is_finite() || self.max_enemy_radius() > 128.0 {
            return Err(
                "maximum enemy radius exceeds the arena's 128-unit clearance budget".into(),
            );
        }
        if !(1..=1000).contains(&self.waves.count) {
            return Err("waves.count must be 1..1000".into());
        }
        if !(1..=4096).contains(&self.pickup_budget.gems)
            || !(1..=512).contains(&self.pickup_budget.healing)
            || !(1..=4096).contains(&self.pickup_budget.golds)
        {
            return Err("pickup budgets must be 1..4096 gems/gold and 1..512 healing items".into());
        }
        number(
            "pickup_budget.lifetime",
            self.pickup_budget.lifetime,
            1.0,
            3600.0,
        )?;
        self.progression
            .curve()
            .map_err(|error| format!("progression: {error}"))?;
        self.waves
            .schedule()
            .map_err(|error| format!("waves: {error}"))?;
        self.waves
            .elite_cadence()
            .map_err(|error| format!("waves: {error}"))?;
        self.spawning.pacing().validate().map_err(str::to_owned)?;
        if self.progression.maximum_level > 1_000_000 {
            return Err("progression.maximum_level must not exceed 1000000".into());
        }
        let p = &self.player;
        let drop = &self.pickup;
        let s = &self.spawning;
        let w = &self.waves;
        let e = &self.enemies;
        for (name, value) in [
            ("player.speed", p.speed),
            ("player.radius", p.radius),
            ("player.health", p.health),
            ("pickup.collect_radius", drop.collect_radius),
            ("pickup.magnet_radius", drop.magnet_radius),
            ("pickup.gem_speed", drop.gem_speed),
            ("pickup.heal_amount", drop.heal_amount),
            ("pickup.heal_collect_radius", drop.heal_collect_radius),
            ("pickup.recycle_distance", drop.recycle_distance),
            ("waves.duration", w.duration),
            ("waves.elite_health_multiplier", w.elite_health_multiplier),
            ("waves.elite_speed_multiplier", w.elite_speed_multiplier),
            ("waves.elite_damage_multiplier", w.elite_damage_multiplier),
            (
                "waves.elite_experience_multiplier",
                w.elite_experience_multiplier,
            ),
            ("spawning.spawn_distance", s.spawn_distance),
            ("spawning.interval_start", s.interval_start),
            ("spawning.minimum_interval", s.minimum_interval),
            ("spawning.batch_growth_seconds", s.batch_growth_seconds),
            ("spawning.recycle_distance", s.recycle_distance),
            ("enemies.base_radius", e.base_radius),
        ] {
            number(name, value, f32::MIN_POSITIVE, 1_000_000.0)?;
        }
        for (name, value) in [
            ("player.contact_invulnerability", p.contact_invulnerability),
            ("player.dodge_recharge", p.dodge_recharge),
            ("player.dodge_distance", p.dodge_distance),
            ("waves.intermission_duration", w.intermission_duration),
            ("spawning.distance_wobble", s.distance_wobble),
            ("spawning.initial_delay", s.initial_delay),
            (
                "spawning.interval_decay_per_second",
                s.interval_decay_per_second,
            ),
            ("spawning.brute_start_seconds", s.brute_start_seconds),
            ("spawning.hunter_start_seconds", s.hunter_start_seconds),
            (
                "spawning.health_growth_per_second",
                s.health_growth_per_second,
            ),
            ("enemies.separation_padding", e.separation_padding),
            ("enemies.separation_strength", e.separation_strength),
            ("enemies.maximum_separation_step", e.maximum_separation_step),
        ] {
            number(name, value, 0.0, 1_000_000.0)?;
        }
        number("spatial_cell_size", self.spatial_cell_size, 32.0, 512.0)?;
        number("waves.duration", w.duration, 1.0, 3600.0)?;
        number(
            "waves.elite_scale_multiplier",
            w.elite_scale_multiplier,
            1.0,
            4.0,
        )?;
        number("player.radius", p.radius, 1.0, 128.0)?;
        number("enemies.base_radius", e.base_radius, 1.0, 128.0)?;
        for enemy in [&e.walker, &e.brute, &e.hunter, &e.ranged, &e.exploder] {
            number("enemy.health", enemy.health, 1.0, 1_000_000.0)?;
            number("enemy.speed", enemy.speed, 0.0, 2000.0)?;
            number(
                "enemy.speed_growth_per_second",
                enemy.speed_growth_per_second,
                0.0,
                10.0,
            )?;
            number(
                "enemy.contact_damage",
                enemy.contact_damage,
                0.0,
                1_000_000.0,
            )?;
            number("enemy.scale", enemy.scale, 0.1, 4.0)?;
        }
        if s.minimum_interval > s.interval_start
            || s.distance_wobble * 0.5 >= s.spawn_distance
            || s.recycle_distance <= s.spawn_distance + s.distance_wobble * 0.5
        {
            return Err("invalid spawning interval or distance bounds".into());
        }
        if !(1..=10_000).contains(&s.max_enemies)
            || !(1..=64).contains(&s.maximum_batch)
            || w.elite_first_wave == 0
            || w.elite_every_waves == 0
            || s.brute_frequency == 0
            || s.hunter_frequency == 0
            || s.ranged_frequency == 0
            || s.exploder_frequency == 0
            || drop.heal_drop_frequency == 0
            || p.dodge_charges == 0
            || p.dodge_charges > 8
        {
            return Err("invalid enemy budget, batch size or event frequency".into());
        }
        Ok(())
    }
}

fn number(name: &str, value: f32, min: f32, max: f32) -> Result<(), String> {
    if !value.is_finite() || !(min..=max).contains(&value) {
        return Err(format!("{name} must be finite and in {min}..={max}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_or_overflowing_progression() {
        let mut config = GameplayConfig::default();
        config.progression.first_cost = 0;
        assert!(config.validate().is_err());
        config.progression.first_cost = u64::MAX;
        assert!(config.validate().is_err());
        config.progression = Default::default();
        config.progression.maximum_level = 1_000_001;
        assert!(config.validate().is_err());
    }
}
