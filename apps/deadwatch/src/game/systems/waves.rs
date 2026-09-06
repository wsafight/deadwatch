use bevy::prelude::*;

use super::super::WaveDirector;

pub fn update_wave_director(time: Res<Time<Fixed>>, mut director: ResMut<WaveDirector>) {
    director.advance(time.delta_secs_f64());
}
