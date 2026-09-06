use bevy::prelude::*;

#[derive(Resource, Default, Deref, DerefMut)]
pub struct EnemySpatialIndex {
    #[deref]
    index: survivors_core::SpatialHash2d<Entity>,
    pub max_travel: f32,
}
