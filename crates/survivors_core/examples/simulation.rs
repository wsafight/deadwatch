use bevy::prelude::*;
use survivors_core::prelude::*;

#[derive(Resource)]
struct Simulation {
    experience: Experience,
    waves: WaveTimeline,
    drops: DropTable<u64>,
    rng: RunRng,
    rewards: Vec<u64>,
}

fn main() {
    App::new()
        .add_plugins(MinimalPlugins)
        .insert_resource(Simulation {
            experience: Experience::new(LevelCurve::linear(30, 48, 12, 100).unwrap()),
            waves: WaveTimeline::new(WaveSchedule::new(30.0, 5.0, Some(10)).unwrap()),
            drops: DropTable::new(
                vec![6],
                vec![WeightedTable::new([(Some(20), 1), (None, 17)]).unwrap()],
            ),
            rng: RunRng::new(42),
            rewards: Vec::new(),
        })
        .add_systems(Update, advance_simulation)
        .run();
}

fn advance_simulation(
    time: Res<Time>,
    mut simulation: ResMut<Simulation>,
    mut exit: MessageWriter<AppExit>,
) {
    let Simulation {
        experience,
        waves,
        drops,
        rng,
        rewards,
    } = &mut *simulation;
    if waves.advance(time.delta_secs_f64()) && waves.snapshot().phase == WavePhase::Active {
        drops.roll_into(rng, rewards);
        for reward in rewards.iter() {
            experience.grant(*reward);
        }
    }
    if waves.snapshot().phase == WavePhase::Complete {
        exit.write(AppExit::Success);
    }
}
