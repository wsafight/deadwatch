use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use survivors_core::{Facing, WorldPosition};
use survivors_gameplay::Player;

pub struct ViewPlugin;
impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        crate::schedule::register(app);
        app.init_resource::<crate::PresentationClock>()
            .add_systems(
                PostUpdate,
                sync_world_transforms.in_set(crate::PresentationSet::Sync),
            )
            .add_systems(
                PostUpdate,
                follow_player.in_set(crate::PresentationSet::Camera),
            );
        #[cfg(feature = "interpolation")]
        app.add_systems(
            PostUpdate,
            crate::interpolation::interpolate_world_transforms.in_set(crate::PresentationSet::Sync),
        );
    }
}
#[cfg(feature = "interpolation")]
type DirectSync = Without<crate::interpolation::InterpolatedVisual>;
#[cfg(not(feature = "interpolation"))]
type DirectSync = ();

#[derive(Component)]
pub struct WorldCamera;
#[derive(Component)]
pub struct WorldVisual {
    pub center_height: f32,
    pub rotation_offset: Quat,
}
impl WorldVisual {
    pub fn at_height(center_height: f32) -> Self {
        Self {
            center_height,
            rotation_offset: Quat::IDENTITY,
        }
    }
}
#[derive(Component)]
pub struct FollowCamera {
    pub offset: Vec3,
    pub response: f32,
}
impl FollowCamera {
    pub fn validate(&self) -> Result<(), survivors_core::ValidationError> {
        if !self.offset.is_finite() {
            return Err(survivors_core::ValidationError::new(
                "camera.offset",
                "must be finite",
            ));
        }
        survivors_core::validate_range("camera.response", self.response, 0.0..=f32::MAX)
    }
}

pub fn world_transform(position: Vec2, center_height: f32) -> Transform {
    Transform::from_translation(logical_to_world(position, center_height))
}
pub fn logical_to_world(position: Vec2, height: f32) -> Vec3 {
    Vec3::new(position.x, height, -position.y)
}
pub fn facing_rotation(facing: Vec2) -> Quat {
    Quat::from_rotation_y(facing.to_angle() + FRAC_PI_2)
}

#[allow(clippy::type_complexity)]
pub fn sync_world_transforms(
    mut entities: Query<
        (
            &WorldPosition,
            &WorldVisual,
            Option<&Facing>,
            &mut Transform,
        ),
        (
            Without<WorldCamera>,
            DirectSync,
            Or<(
                Changed<WorldPosition>,
                Changed<WorldVisual>,
                Changed<Facing>,
                Added<Transform>,
            )>,
        ),
    >,
) {
    for (position, visual, facing, mut transform) in &mut entities {
        let rotation = facing
            .filter(|facing| facing.0 != Vec2::ZERO)
            .map_or(transform.rotation, |facing| {
                facing_rotation(facing.0) * visual.rotation_offset
            });
        let next = Transform {
            translation: logical_to_world(position.0, visual.center_height),
            rotation,
            ..*transform
        };
        transform.set_if_neq(next);
    }
}
#[allow(clippy::type_complexity)]
pub fn follow_player(
    time: Res<Time>,
    players: Query<(&WorldPosition, Option<&Transform>), With<Player>>,
    mut cameras: Query<(&FollowCamera, &mut Transform), (With<WorldCamera>, Without<Player>)>,
) {
    let Ok((player, rendered)) = players.single() else {
        return;
    };
    for (follow, mut camera) in &mut cameras {
        if follow.validate().is_err() || !player.0.is_finite() {
            continue;
        }
        let target = rendered.map_or(logical_to_world(player.0, 0.0), |transform| {
            Vec3::new(transform.translation.x, 0.0, transform.translation.z)
        });
        let desired = target + follow.offset;
        let smoothing = 1.0 - (-follow.response.max(0.0) * time.delta_secs()).exp();
        camera.translation = camera.translation.lerp(desired, smoothing);
    }
}
