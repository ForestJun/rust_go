//! # Hierarchical Grid collision detection
//!
//! Multi-level spatial partitioning algorithm.
//!
//! # Architecture
//!
//! - **Level 0**: Small cells (e.g., 8x8) - for small balls
//! - **Level 1**: Medium cells (e.g., 64x64) - for medium balls
//! - **Level 2**: Large cells (e.g., 512x512) - for large balls
//!
//! # Benefits
//!
//! - Solves the "cell size dilemma" of uniform grids
//! - Small balls in fine-grained cells (fewer neighbors to check)
//! - Large balls in coarse cells (better spatial locality)
//! - Near O(1) lookup for well-distributed objects
//!
//! # Algorithm
//!
//! 1. Assign each ball to a level based on its radius
//! 2. Insert into the grid cells of that level
//! 3. During query: check ball's level + all larger levels

use crate::balls::Ball;
use crate::collision::{CollisionDetector, CollisionResult};
use crate::core::Border;
use std::collections::HashMap;
use uuid::Uuid;
use rayon::prelude::*;

/// Hierarchical grid collision detector
///
/// Uses multiple grid levels with different cell sizes to optimize
/// for balls of varying radii.
#[derive(Debug)]
pub struct HierarchicalCollisionDetection {
    border: Border,
    /// Level configurations
    levels: Vec<LevelConfig>,
    /// Spatial indices for each level
    spatial_indices: Vec<Option<SpatialIndex>>,
}

/// Configuration for a single grid level
#[derive(Debug, Clone)]
struct LevelConfig {
    /// Cell size for this level
    cell_size: f32,
    /// Grid resolution (number of cells along X axis)
    resolution: usize,
    /// Minimum ball radius for this level
    min_radius: f32,
    /// Maximum ball radius for this level
    max_radius: f32,
}

/// Spatial index for a single level
#[derive(Debug)]
struct SpatialIndex {
    /// Grid cells: cell_key -> list of ball indices
    cells: HashMap<GridKey, CellData>,
    /// Ball data for collision checks
    ball_data: Vec<BallData>,
}

/// Cell data - stores ball indices in a contiguous manner
#[derive(Debug, Clone, Copy)]
struct CellData {
    /// Start index in ball_data array
    start: usize,
    /// End index (exclusive) in ball_data array
    end: usize,
}

/// Ball data stored contiguously
#[derive(Debug, Clone)]
struct BallData {
    id: Uuid,
    x: f32,
    y: f32,
    radius: f32,
    /// Which level this ball belongs to
    level: usize,
}

/// Grid cell key
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GridKey {
    /// Cell X coordinate
    cx: isize,
    /// Cell Y coordinate
    cy: isize,
}

impl HierarchicalCollisionDetection {
    /// Create a new hierarchical grid detector
    ///
    /// # Arguments
    ///
    /// * `border` - Map border
    /// * `base_cell_size` - Cell size for level 0 (finest grid)
    /// * `num_levels` - Number of hierarchy levels
    /// * `radius_factor` - Each level's max radius = base_cell_size * radius_factor^level
    pub fn new(border: Border, base_cell_size: f32, num_levels: usize, radius_factor: f32) -> Self {
        let mut levels = Vec::with_capacity(num_levels);
        let mut cell_size = base_cell_size;

        for level in 0..num_levels {
            let resolution = ((border.width() / cell_size).ceil() as usize).max(1);
            let min_radius = if level == 0 {
                0.0
            } else {
                base_cell_size * radius_factor.powi(level as i32 - 1)
            };
            let max_radius = base_cell_size * radius_factor.powi(level as i32);

            levels.push(LevelConfig {
                cell_size,
                resolution,
                min_radius,
                max_radius,
            });

            cell_size *= radius_factor;
        }

        Self {
            border,
            levels,
            spatial_indices: (0..num_levels).map(|_| None).collect(),
        }
    }

    /// Create from configuration
    pub fn from_config(config: &crate::core::CollisionDetectionConfig, width: f32, height: f32) -> Self {
        let border = Border::new(width, height);
        // Use precision_max as base cell size inverse (more precision = smaller cells)
        let base_cell_size = 100.0 / config.precision_max as f32;
        // 3 levels: fine, medium, coarse
        Self::new(border, base_cell_size, 3, 4.0)
    }

    /// Determine which level a ball belongs to based on its radius
    #[inline]
    fn assign_level(&self, radius: f32) -> usize {
        for (level, config) in self.levels.iter().enumerate() {
            if radius <= config.max_radius {
                return level;
            }
        }
        // Fallback to largest level
        self.levels.len() - 1
    }

    /// Convert world position to grid cell key for a given level
    #[inline]
    fn world_to_cell(&self, x: f32, y: f32, level: usize) -> GridKey {
        let config = &self.levels[level];
        let cx = ((x - self.border.minx) / config.cell_size).floor() as isize;
        let cy = ((y - self.border.miny) / config.cell_size).floor() as isize;
        GridKey { cx, cy }
    }

    /// Get cell range that might intersect with a ball
    #[inline]
    fn get_cell_range(&self, ball: &dyn Ball, level: usize) -> (GridKey, GridKey) {
        let config = &self.levels[level];
        let r = ball.radius();
        let x = ball.position().x;
        let y = ball.position().y;

        let min_x = ((x - r - self.border.minx) / config.cell_size).floor() as isize;
        let max_x = ((x + r - self.border.minx) / config.cell_size).ceil() as isize;
        let min_y = ((y - r - self.border.miny) / config.cell_size).floor() as isize;
        let max_y = ((y + r - self.border.miny) / config.cell_size).ceil() as isize;

        (GridKey { cx: min_x, cy: min_y }, GridKey { cx: max_x, cy: max_y })
    }
}

impl CollisionDetector for HierarchicalCollisionDetection {
    fn detect_collisions(
        &mut self,
        query_balls: &[&dyn Ball],
        gallery_balls: &[&dyn Ball],
    ) -> CollisionResult {
        // Phase 1: Build spatial indices for each level
        let num_levels = self.levels.len();
        let mut level_builders: Vec<Vec<BallData>> = (0..num_levels).map(|_| Vec::new()).collect();
        let mut level_cells: Vec<HashMap<GridKey, Vec<usize>>> =
            (0..num_levels).map(|_| HashMap::new()).collect();

        // Assign balls to levels and cells
        for (_idx, &ball) in gallery_balls.iter().enumerate() {
            let radius = ball.radius();
            let level = self.assign_level(radius);
            let cell_key = self.world_to_cell(ball.position().x, ball.position().y, level);

            let ball_idx = level_builders[level].len();
            level_builders[level].push(BallData {
                id: ball.ball_id(),
                x: ball.position().x,
                y: ball.position().y,
                radius,
                level,
            });

            level_cells[level]
                .entry(cell_key)
                .or_default()
                .push(ball_idx);
        }

        // Build contiguous spatial indices
        for level in 0..num_levels {
            let mut cells = HashMap::new();
            let ball_data = level_builders[level].clone();

            for (cell_key, indices) in &level_cells[level] {
                if !indices.is_empty() {
                    let start = indices[0];
                    let end = indices.last().unwrap() + 1;
                    cells.insert(*cell_key, CellData { start, end });
                }
            }

            self.spatial_indices[level] = Some(SpatialIndex { cells, ball_data });
        }

        // Phase 2: Parallel query processing
        let results: Vec<_> = query_balls
            .par_iter()
            .map(|query| {
                let query_id = query.ball_id();
                let query_level = self.assign_level(query.radius());
                let mut collisions = Vec::new();

                // Check all levels >= query_level (larger or equal cells)
                for check_level in query_level..num_levels {
                    if let Some(ref index) = self.spatial_indices[check_level] {
                        let (min_cell, max_cell) = self.get_cell_range(*query, check_level);

                        // Iterate through all cells in range
                        for cx in min_cell.cx..=max_cell.cx {
                            for cy in min_cell.cy..=max_cell.cy {
                                let cell_key = GridKey { cx, cy };
                                if let Some(cell_data) = index.cells.get(&cell_key) {
                                    // Check all balls in this cell
                                    for idx in cell_data.start..cell_data.end {
                                        let candidate = &index.ball_data[idx];
                                        if candidate.id != query_id {
                                            // Quick bounding box check
                                            let dx = (query.position().x - candidate.x).abs();
                                            let dy = (query.position().y - candidate.y).abs();
                                            let r_sum = query.radius() + candidate.radius;

                                            if dx <= r_sum && dy <= r_sum {
                                                // Full collision check
                                                let dist_sq =
                                                    (query.position().x - candidate.x).powi(2) +
                                                    (query.position().y - candidate.y).powi(2);
                                                if dist_sq < r_sum * r_sum {
                                                    collisions.push(candidate.id);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                (query_id, collisions)
            })
            .collect();

        // Convert to HashMap
        results.into_iter().filter(|(_, c)| !c.is_empty()).collect()
    }

    fn reset(&mut self) {
        // Clear all spatial indices
        for index in &mut self.spatial_indices {
            *index = None;
        }
    }

    fn name(&self) -> &'static str {
        "hierarchical"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balls::FoodBall;

    #[test]
    fn test_hierarchical_creation() {
        let border = Border::new(100.0, 100.0);
        let detector = HierarchicalCollisionDetection::new(border, 10.0, 3, 4.0);
        assert_eq!(detector.name(), "hierarchical");
        assert_eq!(detector.levels.len(), 3);
    }

    #[test]
    fn test_level_assignment() {
        let border = Border::new(100.0, 100.0);
        let detector = HierarchicalCollisionDetection::new(border, 10.0, 3, 4.0);

        // Small balls go to level 0
        assert_eq!(detector.assign_level(2.0), 0);
        assert_eq!(detector.assign_level(9.0), 0);

        // Medium balls go to level 1
        assert_eq!(detector.assign_level(15.0), 1);
        assert_eq!(detector.assign_level(35.0), 1);

        // Large balls go to level 2
        assert_eq!(detector.assign_level(50.0), 2);
        assert_eq!(detector.assign_level(200.0), 2);
    }

    #[test]
    fn test_world_to_cell() {
        let border = Border::new(100.0, 100.0);
        let detector = HierarchicalCollisionDetection::new(border, 10.0, 3, 4.0);

        // Level 0 has 10.0 cell size
        let key = detector.world_to_cell(25.0, 35.0, 0);
        assert_eq!(key.cx, 2);
        assert_eq!(key.cy, 3);

        // Level 1 has 40.0 cell size
        let key = detector.world_to_cell(25.0, 35.0, 1);
        assert_eq!(key.cx, 0);
        assert_eq!(key.cy, 0);
    }

    #[test]
    fn test_hierarchical_detection() {
        let border = Border::new(100.0, 100.0);
        let mut detector = HierarchicalCollisionDetection::new(border, 10.0, 3, 4.0);

        let balls = vec![
            FoodBall::new(50.0, 50.0, 5.0),   // Small ball, level 0
            FoodBall::new(50.3, 50.0, 5.0),   // Small ball, collides
            FoodBall::new(50.0, 50.0, 20.0),  // Medium ball, level 1, collides
            FoodBall::new(100.0, 100.0, 5.0), // Far away
        ];

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls, &balls_as_balls);

        // Ball 0 should collide with balls 1 and 2
        assert!(result.contains_key(&balls[0].ball_id()));
        let collisions = &result[&balls[0].ball_id()];
        assert!(collisions.contains(&balls[1].ball_id()));
        assert!(collisions.contains(&balls[2].ball_id()));
    }

    #[test]
    fn test_hierarchical_mixed_sizes() {
        let border = Border::new(100.0, 100.0);
        let mut detector = HierarchicalCollisionDetection::new(border, 10.0, 3, 4.0);

        // Create overlapping balls of varying sizes at the same position
        let balls: Vec<_> = (0..30)
            .map(|i| {
                // Every 3 balls share the same position
                let x = (i / 3) as f32 * 15.0 + 10.0;
                let y = 10.0;
                // Varying radii: 2, 15, 60
                let radius = match i % 3 {
                    0 => 2.0,   // Small ball, level 0
                    1 => 15.0,  // Medium ball, level 1
                    _ => 60.0,  // Large ball, level 2
                };
                FoodBall::new(x, y, radius)
            })
            .collect();

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls, &balls_as_balls);

        // Balls at same position should collide with each other
        let total_collisions: usize = result.values().map(|v| v.len()).sum();
        assert!(total_collisions > 0);

        // Each group of 3 balls at same position should have 2 collisions each
        // (1-2, 1-3, 2-3), but self-collisions are filtered out
        assert!(total_collisions >= 30); // At least some collisions
    }
}
