use pathfinding::prelude::dijkstra_all;

/// Four-connected grid. One reverse shortest-path search serves any number of agents.
#[derive(Debug, Clone)]
pub struct NavigationGrid {
    width: usize,
    height: usize,
    blocked: Vec<bool>,
}
impl NavigationGrid {
    pub fn new(width: usize, height: usize) -> Result<Self, &'static str> {
        let count = width.checked_mul(height).ok_or("grid overflow")?;
        if count == 0 || count > 65536 {
            return Err("grid must contain 1..=65536 cells");
        }
        Ok(Self {
            width,
            height,
            blocked: vec![false; count],
        })
    }
    pub fn block(&mut self, x: usize, y: usize, blocked: bool) {
        if x < self.width && y < self.height {
            self.blocked[y * self.width + x] = blocked;
        }
    }
    pub fn is_blocked(&self, x: usize, y: usize) -> bool {
        x >= self.width || y >= self.height || self.blocked[y * self.width + x]
    }
    pub fn flow(&self, goal: (usize, usize)) -> FlowField {
        let mut next = vec![None; self.blocked.len()];
        if goal.0 >= self.width || goal.1 >= self.height {
            return FlowField {
                width: self.width,
                height: self.height,
                next,
            };
        }
        let root = goal.1 * self.width + goal.0;
        if self.blocked[root] {
            return FlowField {
                width: self.width,
                height: self.height,
                next,
            };
        }
        let paths = dijkstra_all(&root, |&index| {
            let (x, y) = (index % self.width, index / self.width);
            [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ]
            .into_iter()
            .filter(|&(x, y)| x < self.width && y < self.height)
            .map(|(x, y)| y * self.width + x)
            .filter(|&i| !self.blocked[i])
            .map(|i| (i, 1u32))
            .collect::<Vec<_>>()
        });
        next[root] = Some(root);
        for (cell, (parent, _)) in paths {
            next[cell] = Some(parent);
        }
        FlowField {
            width: self.width,
            height: self.height,
            next,
        }
    }
}
#[derive(Debug, Clone)]
pub struct FlowField {
    width: usize,
    height: usize,
    next: Vec<Option<usize>>,
}
impl FlowField {
    pub fn next(&self, x: usize, y: usize) -> Option<(usize, usize)> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.next[y * self.width + x].map(|i| (i % self.width, i / self.width))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes_around_obstacles_and_marks_unreachable_cells() {
        let mut grid = NavigationGrid::new(3, 3).unwrap();
        grid.block(1, 1, true);
        let field = grid.flow((2, 1));
        assert!(field.next(0, 1).is_some());
        assert!(field.next(1, 1).is_none());
    }
}
