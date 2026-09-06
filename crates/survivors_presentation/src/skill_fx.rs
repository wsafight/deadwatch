use crate::{
    PresentationClock, logical_to_world,
    particles::{ParticleBurst, ParticleRequest, ParticleSet, presets},
};
use bevy::prelude::*;
use survivors_core::WorldPosition;
use survivors_gameplay::skills::{Barrier, SkillBook, SkillFeedback, SkillKind};

pub struct SkillFxPlugin;
impl Plugin for SkillFxPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<crate::particles::ParticlePlugin>() {
            app.add_plugins(crate::particles::ParticlePlugin);
        }
        app.add_message::<SkillFeedback>().add_systems(
            PostUpdate,
            draw.after(ParticleSet::Emit).before(ParticleSet::Simulate),
        );
    }
}
struct Flash {
    event: SkillFeedback,
    age: f32,
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut gizmos: Gizmos,
    time: Res<Time>,
    clock: Res<PresentationClock>,
    mut messages: MessageReader<SkillFeedback>,
    mut particles: MessageWriter<ParticleRequest>,
    actors: Query<(&WorldPosition, &Barrier), With<SkillBook>>,
    mut flashes: Local<Vec<Flash>>,
) {
    let dt = if clock.running {
        time.delta_secs()
    } else {
        0.0
    };
    for flash in flashes.iter_mut() {
        flash.age += dt;
    }
    flashes.retain(|f| f.age < 0.5 && actors.contains(f.event.actor));
    for event in messages.read().take(32) {
        if flashes.len() >= 64
            || !actors.contains(event.actor)
            || !event.from.is_finite()
            || !event.to.is_finite()
            || !event.radius.is_finite()
            || !(0.0..=1000.0).contains(&event.radius)
        {
            continue;
        }
        let style = match event.kind {
            SkillKind::Lightning => crate::particles::BurstStyle {
                count: 5,
                color: Color::srgb(1.0, 0.98, 0.5),
                ..presets::impact(false)
            },
            SkillKind::Frost => crate::particles::BurstStyle {
                count: 36,
                lift: Vec2::new(10.0, 45.0),
                ..presets::pulse(event.radius)
            },
            SkillKind::Meteor => crate::particles::BurstStyle {
                count: 36,
                size: Vec2::new(7.0, 13.0),
                speed: Vec2::new(60.0, 180.0),
                ..presets::defeat(1)
            },
            SkillKind::Barrier => crate::particles::BurstStyle {
                count: 8,
                radius: 28.0,
                ..presets::healing()
            },
        };
        particles.write(ParticleRequest::Burst(ParticleBurst::at(
            logical_to_world(event.to, 25.0),
            style,
        )));
        flashes.push(Flash {
            event: *event,
            age: 0.0,
        });
    }
    messages.clear();
    let rotation = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for flash in flashes.iter() {
        let event = &flash.event;
        let t = flash.age / 0.5;
        match event.kind {
            SkillKind::Lightning => {
                let from = logical_to_world(event.from, 30.0);
                let to = logical_to_world(event.to, 30.0);
                let side = (to - from).cross(Vec3::Y).normalize_or_zero() * 9.0;
                let mut previous = from;
                for i in 1..=6 {
                    let point = from.lerp(to, i as f32 / 6.0)
                        + if i == 6 {
                            Vec3::ZERO
                        } else {
                            side * if i % 2 == 0 { -1.0 } else { 1.0 }
                        };
                    gizmos.line(previous, point, Color::srgba(1.0, 0.96, 0.55, 1.0 - t));
                    previous = point;
                }
            }
            SkillKind::Frost | SkillKind::Meteor => {
                let color = if event.kind == SkillKind::Frost {
                    Color::srgba(0.3, 0.85, 1.0, 1.0 - t)
                } else {
                    Color::srgba(1.0, 0.42, 0.16, 1.0 - t)
                };
                let center = logical_to_world(event.to, 5.0);
                gizmos
                    .circle(
                        Isometry3d::new(center, rotation),
                        event.radius * (0.35 + t * 0.65),
                        color,
                    )
                    .resolution(48);
                if event.kind == SkillKind::Meteor {
                    gizmos.line(
                        center,
                        center + Vec3::new(-40.0, 200.0, -30.0) * (1.0 - t),
                        color,
                    );
                }
            }
            SkillKind::Barrier => {}
        }
    }
    for (position, barrier) in actors.iter().take(16) {
        if barrier.current() <= 0.0 {
            continue;
        }
        let center = logical_to_world(position.0, 25.0);
        let color = Color::srgba(
            0.25,
            1.0,
            0.65,
            0.25 + 0.5 * barrier.current() / barrier.capacity(),
        );
        for rotation in [
            rotation,
            Quat::IDENTITY,
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        ] {
            gizmos
                .circle(Isometry3d::new(center, rotation), 30.0, color)
                .resolution(24);
        }
    }
}
