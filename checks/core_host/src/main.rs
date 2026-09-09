use bevy::prelude::*;
use survivors_core::prelude::*;

#[derive(serde::Serialize, serde::Deserialize)]
struct Settings {
    volume: f32,
}
impl SaveSchema for Settings {
    const ID: &'static str = "independent-host-settings";
    const VERSION: u32 = 1;
    fn validate(&self) -> Result<(), String> {
        if self.volume.is_finite() && (0.0..=1.0).contains(&self.volume) {
            Ok(())
        } else {
            Err("invalid volume".into())
        }
    }
}
fn main() {
    let mut health = Attribute::new(100.0, 0.0, 500.0).unwrap();
    health
        .set(
            10,
            StatModifier {
                flat: 20.0,
                ..default()
            },
        )
        .unwrap();
    let mut effects = Effects::<u8>::default();
    effects
        .apply(EffectSpec {
            kind: 1,
            duration: 2.0,
            period: Some(0.5),
            maximum_stacks: 3,
            policy: StackPolicy::Stack,
        })
        .unwrap();
    let mut navigation = FlowNavigation2d::new(
        FlowNavigationSettings {
            min: Vec2::splat(-100.0),
            max: Vec2::splat(100.0),
            cell_size: 20.0,
            direct_path_padding: 1.0,
            boundary_margin: 1.0,
            fallback_search_cells: 4,
        },
        vec![Obstacle {
            center: Vec2::ZERO,
            half_extents: Vec2::new(5.0, 40.0),
        }],
        3.0,
    )
    .unwrap();
    navigation.update_goal(Vec2::X * 80.0);
    let waypoint = navigation.waypoint(Vec2::X * -80.0, Vec2::X * 80.0, 2.0);
    assert_ne!(waypoint, Vec2::X * 80.0);
    let _store = SaveStore::<Settings>::new("settings.json");
    let mut samples = SampleWindow::new(120).unwrap();
    samples.push(16.0);
    let mut scratch = Vec::new();
    let summary = samples.summary_with_scratch(&mut scratch);
    let _verdict = LatencyBudget::new(1, 17.0, 20.0).unwrap().evaluate(summary);
    let obstacles = ObstacleIndex::new(vec![Obstacle {
        center: Vec2::splat(50.0),
        half_extents: Vec2::splat(5.0),
    }])
    .unwrap();
    let _position = obstacles.slide_circle(Vec2::ZERO, Vec2::X, 1.0);
    let mut separation = SeparationSolver::<u64>::default();
    separation.solve(
        [SeparationBody {
            key: 1,
            value: 1,
            position: Vec2::ZERO,
            radius: 1.0,
        }],
        SeparationSettings {
            cell_size: 32.0,
            padding: 1.0,
            strength: 0.5,
            maximum_step: 2.0,
        },
    );
    let _work = separation.work();
    let mut tape = ReplayTape::<[f32; 2], ()>::new(());
    tape.record([0.0, 1.0], 4).unwrap();
    let mut cursor = ReplayCursor::new(2).unwrap();
    assert_eq!(cursor.playback_frame(&tape), Some(&[0.0, 1.0]));
    assert!(
        cursor
            .advance(Some((tape.frames.len(), &tape.checkpoints)), false)
            .unwrap()
            .finished
    );
    let _map: ActionMap<u8> = ActionMap {
        bindings: vec![ActionBinding {
            action: 1,
            keys: vec![KeyCode::Space],
            buttons: vec![],
        }],
        deadzone: 0.2,
    };
    let _impact = sweep_circles(
        Vec2::ZERO,
        Vec2::X * 10.0,
        1.0,
        Vec2::X * 5.0,
        Vec2::X * 5.0,
        1.0,
    );
    let _damage = DamagePacket {
        amount: 10.0,
        kind: DamageKind::Physical,
        critical_chance: 0.0,
        critical_multiplier: 2.0,
    }
    .resolve(Defense::default(), 0.5);
    App::new()
        .add_plugins((MinimalPlugins, SurvivorsCorePlugin::default()))
        .add_systems(
            FixedUpdate,
            integrate_velocity.in_set(SimulationStage::Move),
        );
}
