use super::{Player, PlayerBuild, Velocity};
use bevy::prelude::*;

#[derive(Component, Default)]
pub struct UniqueState {
    pub moving: f32,
    pub first_aid: f32,
    pub unhurt: f32,
}

pub fn tick_unique(
    time: Res<Time<Fixed>>,
    mut players: Query<(&Velocity, &mut UniqueState), With<Player>>,
) {
    let Ok((velocity, mut state)) = players.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    if velocity.0.length_squared() > 1.0 {
        state.moving += dt;
    } else {
        state.moving = 0.0;
    }
    state.first_aid = (state.first_aid - dt).max(0.0);
    state.unhurt += dt;
}

pub fn gale_speed(build: &PlayerBuild, moving: f32) -> f32 {
    if build.rank("gale") == 0 || moving < 1.5 {
        1.0
    } else if build.rank("gale") >= 3 {
        1.14
    } else {
        1.08
    }
}

pub fn weakness_multiplier(build: &PlayerBuild, ratio: f32) -> f32 {
    if build.rank("weakness") == 0 || ratio >= 0.30 {
        1.0
    } else if build.rank("weakness") >= 3 {
        1.20
    } else {
        1.12
    }
}

#[allow(dead_code)]
pub fn first_aid_heal(rank: u32) -> (f32, f32) {
    if rank >= 3 { (14.0, 8.0) } else { (8.0, 12.0) }
}

pub fn iron_reduction(rank: u32) -> f32 {
    if rank == 0 {
        0.0
    } else if rank >= 3 {
        0.35
    } else {
        0.20
    }
}

#[allow(dead_code)]
pub fn combust_chance(rank: u32) -> f32 {
    if rank >= 3 { 0.50 } else { 0.30 }
}

#[allow(dead_code)]
pub fn echo_chance(rank: u32) -> f32 {
    if rank == 0 {
        0.0
    } else if rank >= 3 {
        0.35
    } else {
        0.20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iron_wall_does_nothing_until_ranked() {
        assert_eq!(iron_reduction(0), 0.0);
        assert_eq!(iron_reduction(1), 0.20);
        assert_eq!(iron_reduction(3), 0.35);
    }
}
