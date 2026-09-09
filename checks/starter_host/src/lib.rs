use bevy::prelude::*;
use survivors_core::{SimulationStage as Stage, *};
use survivors_gameplay::{pickups::*, weapons::*, *};
mod combat;
#[cfg(any(feature = "flat", feature = "angled"))]
pub mod controls;

#[derive(Component)]
pub struct Target;
#[derive(Resource, Default)]
pub struct Session {
    pub paused: bool,
    pub restart: bool,
    pub automatic: bool,
    pub movement: Vec2,
    pub seconds: f32,
    pub experience: u64,
    pub shot_cooldown: f32,
}
#[derive(Resource)]
pub struct Targets(pub SpatialHash2d<Entity>);
impl Default for Targets {
    fn default() -> Self {
        Self(SpatialHash2d::default())
    }
}

pub struct StarterGamePlugin;
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StarterReset;
impl Plugin for StarterGamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((SurvivorsCorePlugin::default(), PickupSystemsPlugin))
            .init_resource::<Session>()
            .init_resource::<Targets>()
            .add_message::<DamageRequest<()>>()
            .add_message::<DamageApplied<()>>()
            .add_message::<WeaponImpact>()
            .add_systems(Startup, setup)
            .add_systems(PreUpdate, restart.in_set(StarterReset))
            .configure_sets(
                FixedUpdate,
                (
                    Stage::Prepare,
                    Stage::Move,
                    Stage::Index,
                    Stage::Attack,
                    Stage::Resolve,
                    Stage::Cleanup,
                )
                    .run_if(|session: Res<Session>| !session.paused),
            )
            .add_systems(
                FixedUpdate,
                (tick_lifetimes, movement, snapshot_positions)
                    .chain()
                    .in_set(Stage::Prepare),
            )
            .add_systems(FixedUpdate, integrate_velocity.in_set(Stage::Move))
            .add_systems(FixedUpdate, index.in_set(Stage::Index))
            .add_systems(
                FixedUpdate,
                (combat::fire, combat::bind_attacks)
                    .chain()
                    .in_set(Stage::Attack),
            )
            .add_systems(
                FixedUpdate,
                (
                    combat::hit,
                    combat::apply_impacts,
                    apply_damage::<()>,
                    combat::drop_experience,
                )
                    .chain()
                    .in_set(Stage::Resolve)
                    .before(PickupSet::Consolidate),
            )
            .add_systems(FixedUpdate, collect.in_set(PickupSet::Consume));
    }
}
fn setup(mut commands: Commands) {
    commands.spawn((
        Player,
        RunEntity,
        SimId(1),
        Health::new(100.0),
        WorldPosition::default(),
        PreviousPosition(Vec2::ZERO),
        Velocity::default(),
        Facing::default(),
        Collider { radius: 12.0 },
        Allegiance {
            team: 1,
            hostile_to: 2,
        },
    ));
    for index in 0..8 {
        let position = Vec2::from_angle(index as f32 * std::f32::consts::TAU / 8.0) * 240.0;
        commands.spawn((
            Target,
            RunEntity,
            SimId(index + 2),
            Health::new(40.0),
            WorldPosition(position),
            PreviousPosition(position),
            Velocity::default(),
            Facing::default(),
            Collider { radius: 16.0 },
            Allegiance {
                team: 2,
                hostile_to: 1,
            },
        ));
    }
}
fn movement(
    time: Res<Time<Fixed>>,
    mut session: ResMut<Session>,
    mut players: Query<(&mut Velocity, &mut Facing), With<Player>>,
) {
    session.seconds += time.delta_secs();
    let input = if session.automatic {
        Vec2::from_angle(session.seconds) * 0.25
    } else {
        session.movement
    };
    for (mut velocity, mut facing) in &mut players {
        velocity.0 = input * 180.0;
        if input != Vec2::ZERO {
            facing.0 = input.normalize();
        }
    }
}
fn index(mut targets: ResMut<Targets>, actors: Query<(Entity, &WorldPosition), With<Target>>) {
    targets.0.rebuild(
        64.0,
        actors.iter().map(|(entity, position)| (entity, position.0)),
    );
}
fn collect(mut messages: MessageReader<ExperienceCollected>, mut session: ResMut<Session>) {
    for message in messages.read() {
        session.experience = session.experience.saturating_add(message.value);
    }
}
fn restart(
    mut commands: Commands,
    mut session: ResMut<Session>,
    entities: Query<Entity, (With<RunEntity>, Without<ChildOf>)>,
    mut xp: ResMut<Messages<ExperienceCollected>>,
    mut damage: ResMut<Messages<DamageRequest<()>>>,
    mut applied: ResMut<Messages<DamageApplied<()>>>,
    mut overflow: ResMut<OverflowExperience>,
) {
    if !session.restart {
        return;
    }
    let automatic = session.automatic;
    *session = Session {
        automatic,
        ..default()
    };
    for entity in &entities {
        commands.entity(entity).despawn();
    }
    xp.clear();
    damage.clear();
    applied.clear();
    overflow.0 = 0;
    setup(commands);
}
