use super::*;
use crate::app_state::GameState;
use bevy::prelude::*;
use survivors_gameplay::builds::{ChestCatalog, ChestClock, ChestRarity};
use survivors_gameplay::content::ContentId;
use survivors_gameplay::metagame::ItemCatalog;

#[derive(Component)]
pub struct WorldChest {
    pub rarity: ChestRarity,
}

#[derive(Resource, Debug, Clone)]
pub struct ChestState {
    pub clock: ChestClock,
    pub offer: Vec<ContentId>,
    pub revision: u64,
    pub replace_for: Option<usize>,
}

impl Default for ChestState {
    fn default() -> Self {
        Self::new(&ChestCatalog::default())
    }
}

impl ChestState {
    pub fn new(catalog: &ChestCatalog) -> Self {
        Self {
            clock: ChestClock::new(catalog),
            offer: Vec::new(),
            revision: 0,
            replace_for: None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_timed_chests(
    mut commands: Commands,
    stats: Res<RunStats>,
    framework: Res<framework::FrameworkConfig>,
    mut chests: ResMut<ChestState>,
    mut rng: ResMut<RunRng>,
    players: Query<&WorldPosition, With<Player>>,
    arena: Res<map::Arena>,
) {
    if !chests.clock.due(stats.elapsed) {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    let rare = framework.chests.is_rare(stats.elapsed);
    let radius = rng.range_f32(framework.chests.spawn_inner, framework.chests.spawn_outer);
    let angle = rng.range_f32(0.0, std::f32::consts::TAU);
    let position = arena.spawn_position(player.0 + Vec2::from_angle(angle) * radius, 24.0);
    commands.spawn((
        WorldChest {
            rarity: if rare {
                ChestRarity::Rare
            } else {
                ChestRarity::Normal
            },
        },
        RunEntity,
        WorldPosition(position),
    ));
    chests.clock.advance(&framework.chests);
}

#[allow(clippy::too_many_arguments)]
pub fn open_chests(
    mut commands: Commands,
    state: Res<State<GameState>>,
    players: Query<&WorldPosition, With<Player>>,
    chests: Query<(Entity, &WorldPosition, &WorldChest)>,
    mut chest_state: ResMut<ChestState>,
    framework: Res<framework::FrameworkConfig>,
    inventory: Res<survivors_gameplay::metagame::ItemInventory>,
    mut rng: ResMut<RunRng>,
    mut next: ResMut<NextState<GameState>>,
) {
    if *state.get() != GameState::Playing {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    let Some((entity, _, chest)) = chests
        .iter()
        .find(|(_, position, _)| player.0.distance_squared(position.0) <= 40.0_f32.powi(2))
    else {
        return;
    };
    chest_state.offer = roll_items(&framework.items, &inventory, chest.rarity, &mut rng);
    chest_state.replace_for = None;
    chest_state.revision = chest_state.revision.saturating_add(1);
    commands.entity(entity).try_despawn();
    next.set(GameState::ChestOpen);
}

fn roll_items(
    catalog: &ItemCatalog,
    inventory: &survivors_gameplay::metagame::ItemInventory,
    rarity: ChestRarity,
    rng: &mut RunRng,
) -> Vec<ContentId> {
    let mut pool: Vec<_> = catalog
        .items
        .iter()
        .filter(|item| item.is_effective() && inventory.rank(item.id.as_str()) < 3)
        .map(|item| item.id.clone())
        .collect();
    if pool.is_empty() {
        return catalog.items.iter().map(|i| i.id.clone()).take(3).collect();
    }
    let count = if matches!(rarity, ChestRarity::Rare) {
        4
    } else {
        3
    };
    let mut offer = Vec::new();
    while offer.len() < count && !pool.is_empty() {
        let index = rng.index(pool.len());
        offer.push(pool.swap_remove(index));
    }
    offer
}

#[derive(Message, Debug, Clone)]
pub struct ChooseChest {
    pub revision: u64,
    pub index: usize,
    pub sell: bool,
    pub replace: Option<ContentId>,
}

#[allow(clippy::too_many_arguments)]
pub fn apply_chest_choice(
    state: Res<State<GameState>>,
    mut requests: MessageReader<ChooseChest>,
    mut chest_state: ResMut<ChestState>,
    mut inventory: ResMut<survivors_gameplay::metagame::ItemInventory>,
    mut build: ResMut<PlayerBuild>,
    mut stats: ResMut<RunStats>,
    framework: Res<framework::FrameworkConfig>,
    mut profile: ResMut<profile::Profile>,
    mut next: ResMut<NextState<GameState>>,
) {
    if *state.get() != GameState::ChestOpen {
        return;
    }
    for request in requests.read() {
        if request.revision != chest_state.revision {
            continue;
        }
        let Some(id) = chest_state.offer.get(request.index).cloned() else {
            continue;
        };
        if request.sell {
            stats.gold = stats.gold.saturating_add(8);
        } else {
            let unique = framework.items.get(id.as_str()).is_some_and(|i| i.unique);
            let added = if let Some(drop) = &request.replace {
                inventory.replace(drop, id.clone(), unique).is_ok()
            } else {
                match inventory.add(id.clone(), unique) {
                    Ok(_) => true,
                    Err(_) => {
                        chest_state.replace_for = Some(request.index);
                        continue;
                    }
                }
            };
            if added {
                let _ = build.apply_item_modifiers(&inventory.modifiers(&framework.items));
                let _ = profile.transact(|data| data.progress.unlock_item(id.clone()));
            }
        }
        chest_state.offer.clear();
        chest_state.replace_for = None;
        next.set(GameState::Playing);
        break;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> ItemCatalog {
        framework::FrameworkConfig::default().items
    }

    #[test]
    fn normal_chests_offer_three_items_and_rare_offer_four() {
        let catalog = catalog();
        let inventory = survivors_gameplay::metagame::ItemInventory::default();
        let mut rng = RunRng::new(9);
        let normal = roll_items(&catalog, &inventory, ChestRarity::Normal, &mut rng);
        let rare = roll_items(&catalog, &inventory, ChestRarity::Rare, &mut rng);
        assert_eq!(normal.len(), 3);
        assert_eq!(rare.len(), 4);
        for item in normal.iter().chain(rare.iter()) {
            assert!(catalog.get(item.as_str()).is_some());
        }
    }

    #[test]
    fn offers_have_no_duplicates_across_seeds() {
        let catalog = catalog();
        let inventory = survivors_gameplay::metagame::ItemInventory::default();
        for seed in 0..32 {
            let mut rng = RunRng::new(seed);
            let offer = roll_items(&catalog, &inventory, ChestRarity::Rare, &mut rng);
            let unique: std::collections::BTreeSet<_> = offer.iter().collect();
            assert_eq!(unique.len(), offer.len());
        }
    }

    #[test]
    fn maxed_items_leave_the_pool() {
        let catalog = catalog();
        let mut inventory = survivors_gameplay::metagame::ItemInventory::with_slots(12);
        let first = catalog
            .items
            .iter()
            .find(|item| item.is_effective())
            .expect("default catalog has effective items")
            .id
            .clone();
        for _ in 0..3 {
            inventory.add(first.clone(), false).expect("stack to max");
        }
        assert_eq!(inventory.rank(first.as_str()), 3);
        let mut rng = RunRng::new(3);
        let offer = roll_items(&catalog, &inventory, ChestRarity::Rare, &mut rng);
        assert!(!offer.contains(&first));
    }

    #[test]
    fn fully_exhausted_pool_falls_back_to_raw_items() {
        let catalog = catalog();
        let mut inventory = survivors_gameplay::metagame::ItemInventory::with_slots(12);
        for item in catalog.items.iter().filter(|i| i.is_effective()) {
            for _ in 0..3 {
                let _ = inventory.add(item.id.clone(), false);
            }
        }
        let mut rng = RunRng::new(3);
        let offer = roll_items(&catalog, &inventory, ChestRarity::Normal, &mut rng);
        assert_eq!(offer.len(), 3, "fallback still produces three picks");
    }

    fn chest_app(state: GameState) -> App {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .insert_state(state)
            .init_resource::<ChestState>()
            .init_resource::<survivors_gameplay::metagame::ItemInventory>()
            .init_resource::<PlayerBuild>()
            .init_resource::<RunStats>()
            .init_resource::<framework::FrameworkConfig>()
            .insert_resource(profile::Profile::memory(profile::ProfileData::default()))
            .add_message::<ChooseChest>()
            .add_systems(Update, apply_chest_choice);
        app
    }

    fn seed_offer(app: &mut App) {
        let catalog = catalog();
        let ids: Vec<_> = catalog.items.iter().map(|i| i.id.clone()).take(3).collect();
        let mut chest = app.world_mut().resource_mut::<ChestState>();
        chest.offer = ids;
        chest.revision = 1;
    }

    #[test]
    fn selling_grants_gold_and_returns_to_playing() {
        let mut app = chest_app(GameState::ChestOpen);
        seed_offer(&mut app);
        app.world_mut().write_message(ChooseChest {
            revision: 1,
            index: 0,
            sell: true,
            replace: None,
        });
        app.update();
        assert_eq!(app.world().resource::<RunStats>().gold, 8);
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Pending(GameState::Playing)
        ));
        assert!(app.world().resource::<ChestState>().offer.is_empty());
    }

    #[test]
    fn stale_revisions_and_out_of_range_indices_are_ignored() {
        let mut app = chest_app(GameState::ChestOpen);
        seed_offer(&mut app);
        for (revision, index) in [(0, 0), (2, 0), (1, 99)] {
            app.world_mut().write_message(ChooseChest {
                revision,
                index,
                sell: false,
                replace: None,
            });
        }
        app.update();
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Unchanged
        ));
        assert_eq!(app.world().resource::<ChestState>().offer.len(), 3);
    }

    #[test]
    fn choosing_outside_chest_open_state_is_ignored() {
        let mut app = chest_app(GameState::Playing);
        seed_offer(&mut app);
        app.world_mut().write_message(ChooseChest {
            revision: 1,
            index: 0,
            sell: true,
            replace: None,
        });
        app.update();
        assert_eq!(app.world().resource::<RunStats>().gold, 0);
    }

    #[test]
    fn full_inventory_prompts_a_replace_choice() {
        let mut app = chest_app(GameState::ChestOpen);
        seed_offer(&mut app);
        let catalog = catalog();
        // Fill the inventory with distinct items that are not in the offer.
        {
            let mut inventory = app
                .world_mut()
                .resource_mut::<survivors_gameplay::metagame::ItemInventory>();
            inventory.slots = 1;
            let filler = catalog
                .items
                .iter()
                .map(|i| i.id.clone())
                .nth(3)
                .expect("fourth item exists");
            inventory.add(filler, false).expect("fill inventory");
        }
        app.world_mut().write_message(ChooseChest {
            revision: 1,
            index: 0,
            sell: false,
            replace: None,
        });
        app.update();
        assert_eq!(
            app.world().resource::<ChestState>().replace_for,
            Some(0),
            "full inventory asks which item to replace"
        );
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Unchanged
        ));
    }
}
