use bevy::prelude::*;
use survivors_core::WorldPosition;
use survivors_gameplay::{ExperienceGem, Player, Projectile};
use survivors_presentation::{
    PresentationSet,
    sprite::{SpriteViewPlugin, SpriteVisual},
};
use survivors_starter_host::{StarterGamePlugin, Target, controls};

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, StarterGamePlugin, SpriteViewPlugin))
        .insert_resource(ClearColor(Color::srgb(0.03, 0.04, 0.04)))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(Camera2d);
        })
        .add_systems(
            PreUpdate,
            controls::keyboard
                .after(bevy::input::InputSystems)
                .before(survivors_starter_host::StarterReset),
        )
        .add_systems(
            PostUpdate,
            (controls::hide_inactive, visuals)
                .chain()
                .in_set(PresentationSet::Proxies),
        )
        .run();
}
#[allow(clippy::type_complexity)]
fn visuals(
    mut commands: Commands,
    actors: Query<
        (
            Entity,
            Option<&Player>,
            Option<&Target>,
            Option<&Projectile>,
        ),
        (
            With<WorldPosition>,
            Or<(
                Added<Player>,
                Added<Target>,
                Added<Projectile>,
                Added<ExperienceGem>,
            )>,
        ),
    >,
) {
    for (entity, player, target, projectile) in &actors {
        let (color, size) = if player.is_some() {
            (Color::srgb(0.1, 0.8, 0.5), 24.0)
        } else if target.is_some() {
            (Color::srgb(0.9, 0.2, 0.2), 32.0)
        } else if projectile.is_some() {
            (Color::srgb(1.0, 0.85, 0.2), 8.0)
        } else {
            (Color::srgb(0.1, 0.6, 1.0), 10.0)
        };
        commands.entity(entity).insert((
            Sprite::from_color(color, Vec2::splat(size)),
            SpriteVisual::default(),
            Visibility::Visible,
        ));
    }
}
