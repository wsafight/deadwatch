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
