//! # Spatial Hash Grid for fast proximity queries
//!
//! O(n) collision detection using spatial partitioning.

use nalgebra::Vector2;
use std::collections::HashMap;
use uuid::Uuid;

/// Spatial hash grid for fast collision detection
pub struct SpatialHashGrid {
    cells: HashMap<(i32, i32), Vec<CellEntry>>,
    cell_size: f32,
}

struct CellEntry {
    ball_id: Uuid,
    position: Vector2<f32>,
    radius: f32,
    score: f32,
    frame_since_last_split: usize,
}

impl SpatialHashGrid {
    /// Create a new spatial hash grid
    pub fn new(cell_size: f32) -> Self {
        Self {
            cells: HashMap::new(),
            cell_size,
        }
    }

    /// Insert a ball into the grid
    pub fn insert(
        &mut self,
        ball_id: Uuid,
        position: Vector2<f32>,
        radius: f32,
        score: f32,
        frame_since_last_split: usize,
    ) {
        let cell = self.world_to_cell(position.x, position.y);
        let entry = CellEntry {
            ball_id,
            position,
            radius,
            score,
            frame_since_last_split,
        };
        self.cells.entry(cell).or_insert_with(Vec::new).push(entry);
    }

    /// Clear the grid
    pub fn clear(&mut self) {
        self.cells.clear();
    }

    /// Get all potentially colliding pairs for each cell
    pub fn get_collision_pairs(&self) -> Vec<(Uuid, Uuid)> {
        let mut pairs = Vec::new();

        for (_cell, entries) in &self.cells {
            let len = entries.len();
            for i in 0..len {
                for j in (i + 1)..len {
                    pairs.push((entries[i].ball_id, entries[j].ball_id));
                }
            }
        }

        pairs
    }

    /// Get entries that might overlap with a given ball
    pub fn get_nearby_entries<F>(
        &self,
        ball_id: Uuid,
        position: &Vector2<f32>,
        _radius: f32,
        mut callback: F,
    ) where
        F: FnMut(Uuid, Vector2<f32>, f32, f32, usize),
    {
        // Check current cell and adjacent cells (3x3 grid)
        let center_cell = self.world_to_cell(position.x, position.y);

        for dy in -1..=1 {
            for dx in -1..=1 {
                let cell = (center_cell.0 + dx, center_cell.1 + dy);
                if let Some(entries) = self.cells.get(&cell) {
                    for entry in entries {
                        if entry.ball_id != ball_id {
                            callback(
                                entry.ball_id,
                                entry.position,
                                entry.radius,
                                entry.score,
                                entry.frame_since_last_split,
                            );
                        }
                    }
                }
            }
        }
    }

    /// Convert world position to cell coordinates
    #[inline]
    fn world_to_cell(&self, x: f32, y: f32) -> (i32, i32) {
        (
            (x / self.cell_size).floor() as i32,
            (y / self.cell_size).floor() as i32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spatial_hash_insert() {
        let mut grid = SpatialHashGrid::new(10.0);
        let id1 = Uuid::new_v4();
        let id2 = Uuid::new_v4();
        grid.insert(id1, Vector2::new(5.0, 5.0), 1.0, 100.0, 0);

        // Check id1 was inserted by querying with id2 (nearby position)
        let mut found = false;
        grid.get_nearby_entries(id2, &Vector2::new(5.0, 5.0), 20.0, |id, _, _, _, _| {
            if id == id1 {
                found = true;
            }
        });
        assert!(found);
    }

    #[test]
    fn test_spatial_hash_nearby() {
        let mut grid = SpatialHashGrid::new(10.0);
        let id1 = Uuid::new_v4();
        let id2 = Uuid::new_v4();

        grid.insert(id1, Vector2::new(5.0, 5.0), 1.0, 100.0, 0);
        grid.insert(id2, Vector2::new(6.0, 6.0), 1.0, 100.0, 0);

        // id2 should be found when querying nearby id1
        let mut found_ids = Vec::new();
        grid.get_nearby_entries(id1, &Vector2::new(5.0, 5.0), 20.0, |id, _, _, _, _| {
            found_ids.push(id);
        });

        assert!(found_ids.contains(&id2));
    }
}
