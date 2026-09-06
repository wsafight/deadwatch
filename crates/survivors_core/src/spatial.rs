use bevy::platform::collections::HashMap;
use bevy::prelude::*;

#[derive(Debug)]
struct SpatialCell<T> {
    generation: u64,
    entries: Vec<T>,
}

impl<T> Default for SpatialCell<T> {
    fn default() -> Self {
        Self {
            generation: 0,
            entries: Vec::new(),
        }
    }
}

#[derive(Resource, Debug)]
pub struct SpatialHash2d<T: Send + Sync + 'static> {
    cell_size: f32,
    generation: u64,
    indexed_entries: usize,
    occupied_cells: usize,
    active_cells: Vec<IVec2>,
    cells: HashMap<IVec2, SpatialCell<T>>,
}

impl<T: Send + Sync + 'static> Default for SpatialHash2d<T> {
    fn default() -> Self {
        Self {
            cell_size: 96.0,
            generation: 0,
            indexed_entries: 0,
            occupied_cells: 0,
            active_cells: Vec::new(),
            cells: HashMap::new(),
        }
    }
}

impl<T: Copy + Send + Sync + 'static> SpatialHash2d<T> {
    pub fn rebuild(&mut self, cell_size: f32, entries: impl Iterator<Item = (T, Vec2)>) {
        self.cell_size = if cell_size.is_finite() {
            cell_size.max(1.0)
        } else {
            96.0
        };
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            self.cells.clear();
            self.generation = 1;
        }
        self.indexed_entries = 0;
        self.occupied_cells = 0;
        self.active_cells.clear();
        let generation = self.generation;

        for (entry, position) in entries {
            if !position.is_finite() {
                continue;
            }
            let cell_key = self.cell(position);
            let cell = self.cells.entry(cell_key).or_default();
            if cell.generation != generation {
                cell.generation = generation;
                cell.entries.clear();
                self.occupied_cells += 1;
                self.active_cells.push(cell_key);
            }
            cell.entries.push(entry);
            self.indexed_entries += 1;
        }

        if generation.is_multiple_of(300) {
            self.cells.retain(|_, cell| cell.generation == generation);
        }
    }

    /// Candidate order is unspecified. Large searches visit occupied cells instead of empty grid space.
    /// Nonfinite centers/radii and negative radii return no candidates.
    pub fn nearby(&self, center: Vec2, radius: f32) -> impl Iterator<Item = T> + '_ {
        let extent = Vec2::splat(radius.max(0.0));
        let min = self.cell(center - extent);
        let max = self.cell(center + extent);
        let cells = &self.cells;
        let generation = self.generation;
        let valid = center.is_finite() && radius.is_finite() && radius >= 0.0;
        let width = (i64::from(max.x) - i64::from(min.x) + 1).max(0) as u64;
        let height = (i64::from(max.y) - i64::from(min.y) + 1).max(0) as u64;
        let direct = width.saturating_mul(height) <= self.active_cells.len() as u64;
        let grid = (min.x..=max.x).flat_map(move |x| {
            (min.y..=max.y).flat_map(move |y| {
                cells
                    .get(&IVec2::new(x, y))
                    .filter(|cell| cell.generation == generation)
                    .into_iter()
                    .flat_map(|cell| cell.entries.iter().copied())
            })
        });
        let occupied = self
            .active_cells
            .iter()
            .filter(move |key| key.x >= min.x && key.x <= max.x && key.y >= min.y && key.y <= max.y)
            .flat_map(move |key| cells[key].entries.iter().copied());
        (valid && direct)
            .then_some(grid)
            .into_iter()
            .flatten()
            .chain((valid && !direct).then_some(occupied).into_iter().flatten())
    }

    pub fn occupied_cells(&self) -> usize {
        self.occupied_cells
    }

    pub fn indexed_entities(&self) -> usize {
        self.indexed_entries
    }

    fn cell(&self, position: Vec2) -> IVec2 {
        (position / self.cell_size).floor().as_ivec2()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearby_only_visits_overlapping_cells() {
        let mut index = SpatialHash2d::default();
        index.rebuild(
            100.0,
            [(1_u32, Vec2::new(25.0, 20.0)), (2, Vec2::new(700.0, 0.0))].into_iter(),
        );

        let found: Vec<_> = index.nearby(Vec2::ZERO, 50.0).collect();

        assert!(found.contains(&1));
        assert!(!found.contains(&2));
    }

    #[test]
    fn huge_sparse_queries_skip_stale_cells_and_invalid_positions() {
        let mut index = SpatialHash2d::default();
        index.rebuild(32.0, [(1, Vec2::ZERO)].into_iter());
        index.rebuild(
            32.0,
            [(2, Vec2::splat(1000.0)), (3, Vec2::splat(f32::NAN))].into_iter(),
        );
        assert_eq!(index.nearby(Vec2::ZERO, f32::MAX).collect::<Vec<_>>(), [2]);
        assert_eq!(index.indexed_entities(), 1);
        assert_eq!(index.nearby(Vec2::ZERO, f32::INFINITY).count(), 0);
        assert_eq!(index.nearby(Vec2::splat(f32::NAN), 1.0).count(), 0);
        index.rebuild(64.0, std::iter::empty());
        assert_eq!(index.nearby(Vec2::ZERO, 1_000_000.0).count(), 0);
    }

    #[test]
    fn direct_and_occupied_cell_paths_return_the_same_candidates() {
        let mut index = SpatialHash2d::default();
        index.rebuild(
            10.0,
            (0..100).map(|id| (id, Vec2::new(id as f32 * 10.0, 0.0))),
        );
        assert_eq!(
            index.nearby(Vec2::new(25.0, 5.0), 0.0).collect::<Vec<_>>(),
            [2]
        );
        let mut found: Vec<_> = index.nearby(Vec2::ZERO, 25.0).collect();
        found.sort_unstable();
        assert_eq!(found, [0, 1, 2]);
        index.rebuild(
            10.0,
            (0..3).map(|id| (id, Vec2::new(id as f32 * 10.0, 0.0))),
        );
        assert_eq!(index.nearby(Vec2::ZERO, 25.0).collect::<Vec<_>>(), found);
    }
}
