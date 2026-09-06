use bevy::prelude::*;
use survivors_core::prelude::*;

#[derive(Resource)]
struct Loadout(WeaponSlots<&'static str>);

fn main() {
    App::new()
        .add_plugins((MinimalPlugins, SurvivorsCorePlugin::default()))
        .init_resource::<SpatialHash2d<Entity>>()
        .add_systems(Startup, setup)
        .add_systems(FixedUpdate, (integrate_velocity, index_positions).chain())
        .run();
}

fn setup(mut commands: Commands) {
    let mut loadout = Loadout(WeaponSlots::new(4));
    loadout.0.equip_or_upgrade("starter", 4).unwrap();
    commands.insert_resource(loadout);
    commands.spawn((
        WorldPosition::default(),
        Velocity(Vec2::new(10.0, 0.0)),
        Collider { radius: 10.0 },
        Health::new(100.0),
    ));
}

fn index_positions(
    mut index: ResMut<SpatialHash2d<Entity>>,
    positions: Query<(Entity, &WorldPosition)>,
) {
    index.rebuild(
        96.0,
        positions
            .iter()
            .map(|(entity, position)| (entity, position.0)),
    );
}
