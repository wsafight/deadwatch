use super::*;
pub fn keyboard(keys: Res<ButtonInput<KeyCode>>, mut session: ResMut<Session>) {
    if keys.just_pressed(KeyCode::Escape) {
        session.paused = !session.paused;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        session.restart = true;
    }
    session.movement = Vec2::new(
        f32::from(keys.pressed(KeyCode::KeyD)) - f32::from(keys.pressed(KeyCode::KeyA)),
        f32::from(keys.pressed(KeyCode::KeyW)) - f32::from(keys.pressed(KeyCode::KeyS)),
    )
    .normalize_or_zero();
}
pub fn clock(session: Res<Session>, mut clock: ResMut<survivors_presentation::PresentationClock>) {
    clock.running = !session.paused;
}
#[allow(clippy::type_complexity)]
pub fn hide_inactive(
    mut visuals: Query<
        &mut Visibility,
        Or<(
            Added<InactiveProjectile>,
            Added<InactiveExperienceGem>,
            Added<InactiveHealingPickup>,
        )>,
    >,
) {
    for mut visibility in &mut visuals {
        *visibility = Visibility::Hidden;
    }
}
