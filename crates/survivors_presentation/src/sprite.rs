use bevy::prelude::*;
use survivors_core::{Facing, WorldPosition};

/// An entity uses either SpriteVisual (XY) or WorldVisual (XZ), never both.
#[derive(Component, Default)]
pub struct SpriteVisual {
    pub depth: f32,
    pub rotation_offset: f32,
}
pub struct SpriteViewPlugin;
impl Plugin for SpriteViewPlugin {
    fn build(&self, app: &mut App) {
        crate::schedule::register(app);
        app.add_systems(
            PostUpdate,
            sync_sprite_transforms.in_set(crate::PresentationSet::Sync),
        );
    }
}
#[allow(clippy::type_complexity)]
pub fn sync_sprite_transforms(
    mut actors: Query<
        (
            &WorldPosition,
            &SpriteVisual,
            Option<&Facing>,
            &mut Transform,
        ),
        Or<(
            Changed<WorldPosition>,
            Changed<SpriteVisual>,
            Changed<Facing>,
            Added<Transform>,
        )>,
    >,
) {
    for (position, visual, facing, mut transform) in &mut actors {
        if !position.0.is_finite()
            || !visual.depth.is_finite()
            || !visual.rotation_offset.is_finite()
        {
            continue;
        }
        let rotation = facing
            .filter(|f| f.0.is_finite() && f.0 != Vec2::ZERO)
            .map_or(transform.rotation, |f| {
                Quat::from_rotation_z(f.0.to_angle() + visual.rotation_offset)
            });
        let next = Transform {
            translation: position.0.extend(visual.depth),
            rotation,
            ..*transform
        };
        transform.set_if_neq(next);
    }
}
