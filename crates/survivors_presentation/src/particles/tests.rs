use super::*;
use bevy::{mesh::VertexAttributeValues, time::TimeUpdateStrategy};
use std::time::Duration;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(ParticlePlugin)
        .insert_resource(PresentationClock { running: true })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            0.05,
        )));
    app.update();
    app
}

#[test]
fn presets_and_limits_are_valid_and_reject_nan() {
    for style in [
        presets::muzzle(),
        presets::impact(false),
        presets::impact(true),
        presets::hurt(),
        presets::defeat(2),
        presets::pickup(),
        presets::healing(),
        presets::level_up(),
        presets::pulse(200.0),
    ] {
        assert!(style.validate().is_ok());
    }
    assert!(
        ParticleSettings {
            max_active: settings::HARD_LIMIT + 1,
            ..default()
        }
        .validate()
        .is_err()
    );
    assert!(
        BurstStyle {
            lifetime: Vec2::new(f32::NAN, 1.0),
            ..default()
        }
        .validate()
        .is_err()
    );
    assert!(
        BurstStyle {
            count: 257,
            ..default()
        }
        .validate()
        .is_err()
    );
    assert!(presets::pulse(f32::NAN).validate().is_err());
}

#[test]
fn capacity_frame_budget_and_culling_bound_particle_work() {
    let mut field = ParticleField::default();
    let settings = ParticleSettings {
        max_active: 10,
        ..default()
    };
    let mut burst = ParticleBurst::at(Vec3::ZERO, presets::level_up());
    assert_eq!(field.emit(&burst, &settings, 6), 6);
    assert_eq!(field.emit(&burst, &settings, 6), 4);
    assert_eq!(field.emit(&burst, &settings, 6), 0);
    field.clear();
    burst.position.x = settings.cull_distance + 1.0;
    assert_eq!(field.emit(&burst, &settings, 6), 0);
    burst.position = Vec3::splat(f32::NAN);
    assert_eq!(field.emit(&burst, &settings, 6), 0);
    assert!(field.is_empty());
}

#[test]
fn stopped_clock_freezes_particles_and_elapsed_time_expires_them() {
    let mut field = ParticleField::default();
    field.emit(
        &ParticleBurst::at(Vec3::ZERO, presets::muzzle()),
        &ParticleSettings::default(),
        6,
    );
    let before = field.particles[0].position;
    field.advance(0.0);
    assert_eq!(field.particles[0].position, before);
    field.advance(0.05);
    assert_ne!(field.particles[0].position, before);
    field.advance(20.0);
    assert!(field.is_empty());
}

#[test]
fn quality_drops_low_priority_and_scales_admitted_counts() {
    let mut field = ParticleField::default();
    let mut settings = ParticleSettings {
        quality: EffectQuality::Low,
        ..default()
    };
    let cosmetic =
        ParticleBurst::at(Vec3::ZERO, presets::pickup()).with_priority(EffectPriority::Ambient);
    assert_eq!(field.emit(&cosmetic, &settings, 64), 0);
    let combat = ParticleBurst::at(Vec3::ZERO, presets::impact(false));
    let scaled = usize::from(settings.quality.scale_count(combat.style.count));
    assert_eq!(field.emit(&combat, &settings, 64), scaled);
    settings.quality = EffectQuality::High;
    field.clear();
    assert_eq!(
        field.emit(
            &cosmetic.with_priority(EffectPriority::Cosmetic),
            &settings,
            64
        ),
        usize::from(presets::pickup().count)
    );
}

#[test]
fn requests_are_consumed_once_and_do_not_allocate_per_particle_assets_or_entities() {
    let mut app = app();
    app.world_mut()
        .resource_mut::<ParticleSettings>()
        .max_per_frame = 10;
    app.world_mut().resource_mut::<PresentationClock>().running = false;
    let entities = app.world().entities().len();
    for _ in 0..100 {
        app.world_mut()
            .write_message(ParticleRequest::Burst(ParticleBurst::at(
                Vec3::ZERO,
                presets::impact(false),
            )));
    }
    app.update();
    assert_eq!(app.world().resource::<ParticleField>().len(), 10);
    assert_eq!(app.world().resource::<ParticleStats>().spawned, 10);
    app.update();
    assert_eq!(app.world().resource::<ParticleStats>().spawned, 10);
    assert_eq!(app.world().entities().len(), entities);
    assert_eq!(app.world().resource::<Assets<Mesh>>().len(), 1);
    assert_eq!(app.world().resource::<Assets<StandardMaterial>>().len(), 1);
    assert_eq!(app.world().resource::<Assets<Image>>().len(), 1);
    app.world_mut().write_message(ParticleRequest::Clear);
    app.update();
    assert!(app.world().resource::<ParticleField>().is_empty());
}

#[test]
fn disable_and_budget_reduction_clear_or_trim_existing_particles() {
    let mut app = app();
    app.world_mut().resource_mut::<PresentationClock>().running = false;
    app.world_mut()
        .write_message(ParticleRequest::Burst(ParticleBurst::at(
            Vec3::ZERO,
            presets::level_up(),
        )));
    app.update();
    app.world_mut()
        .resource_mut::<ParticleSettings>()
        .max_active = 2;
    app.update();
    assert_eq!(app.world().resource::<ParticleField>().len(), 2);
    app.world_mut().resource_mut::<ParticleSettings>().enabled = false;
    app.update();
    assert!(app.world().resource::<ParticleField>().is_empty());
}

#[test]
fn one_batch_contains_finite_indexed_camera_facing_quads_and_fading_colors() {
    let mut field = ParticleField::default();
    field.emit(
        &ParticleBurst::at(Vec3::new(10.0, 20.0, 30.0), presets::pickup()),
        &ParticleSettings::default(),
        8,
    );
    let mut mesh = render::empty_mesh();
    render::write_mesh(&mut mesh, &field.particles, Vec3::X, Vec3::Y);
    assert_eq!(mesh.count_vertices(), 32);
    assert_eq!(mesh.indices().unwrap().len(), 48);
    let VertexAttributeValues::Float32x3(positions) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap()
    else {
        panic!()
    };
    assert!(positions.iter().flatten().all(|value| value.is_finite()));
    assert_ne!(positions[0], positions[1]);
    field.advance(0.1);
    render::write_mesh(&mut mesh, &field.particles, Vec3::X, Vec3::Y);
    let VertexAttributeValues::Float32x4(colors) = mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
    else {
        panic!()
    };
    assert!(colors.iter().all(|color| color[3] < 1.0 && color[3] > 0.0));
}

#[test]
fn visual_sampling_does_not_consume_the_simulation_rng() {
    let mut app = app();
    app.insert_resource(survivors_core::RunRng::new(12));
    let before = app.world().resource::<survivors_core::RunRng>().state();
    app.world_mut()
        .write_message(ParticleRequest::Burst(ParticleBurst::at(
            Vec3::ZERO,
            presets::level_up(),
        )));
    app.update();
    assert_eq!(app.world().resource::<ParticleField>().len(), 48);
    assert_eq!(
        app.world().resource::<survivors_core::RunRng>().state(),
        before
    );
}

#[test]
fn pause_freezes_state_and_missing_camera_does_not_prevent_expiry() {
    let mut app = app();
    let camera = app
        .world_mut()
        .spawn((crate::WorldCamera, GlobalTransform::IDENTITY))
        .id();
    app.world_mut()
        .write_message(ParticleRequest::Burst(ParticleBurst::at(
            Vec3::ZERO,
            presets::muzzle(),
        )));
    app.update();
    let batch = app
        .world_mut()
        .query_filtered::<Entity, With<render::ParticleBatch>>()
        .single(app.world())
        .unwrap();
    assert_eq!(
        app.world().get::<Visibility>(batch),
        Some(&Visibility::Visible)
    );
    app.world_mut().resource_mut::<PresentationClock>().running = false;
    let before = app.world().resource::<ParticleField>().particles[0].position;
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(
        app.world().resource::<ParticleField>().particles[0].position,
        before
    );
    app.world_mut().despawn(camera);
    app.world_mut().resource_mut::<PresentationClock>().running = true;
    for _ in 0..10 {
        app.update();
    }
    assert!(app.world().resource::<ParticleField>().is_empty());
    assert_eq!(
        app.world().get::<Visibility>(batch),
        Some(&Visibility::Hidden)
    );
}

#[test]
fn clear_respects_order_and_does_not_refund_the_frame_budget() {
    let mut app = app();
    app.world_mut()
        .resource_mut::<ParticleSettings>()
        .max_per_frame = 8;
    let burst = ParticleRequest::Burst(ParticleBurst::at(Vec3::ZERO, presets::pickup()));
    app.world_mut().write_message(burst);
    app.world_mut().write_message(ParticleRequest::Clear);
    app.world_mut().write_message(burst);
    app.update();
    assert!(app.world().resource::<ParticleField>().is_empty());
    assert_eq!(app.world().resource::<ParticleStats>().spawned, 8);
    app.world_mut().write_message(burst);
    app.update();
    assert_eq!(app.world().resource::<ParticleField>().len(), 8);
}
