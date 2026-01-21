#![allow(dead_code)]
//! # Precision collision detection (Optimized V4 - SoA + SIMD + Zero-Alloc)
//!
//! Extreme optimizations:
//! - SoA (Structure of Arrays) layout for direct SIMD loading
//! - AVX2 SIMD batch processing (8 balls at once)
//! - Flat grid with array-based linked list
//! - map_init for thread-local BitSet (zero allocation per frame)
//! - Deferred UUID lookup (only for colliding balls)

use crate::balls::Ball;
use crate::collision::{CollisionDetector, CollisionResult};
use crate::core::Border;
use uuid::Uuid;
use wide::{f32x8, CmpLe};

const PARALLEL_THRESHOLD: usize = 500;

#[derive(Debug)]
pub struct PrecisionCollisionDetectionSimd {
    border: Border,
    grid_width: usize,
    grid_height: usize,
    cell_size: f32,

    heads: Vec<i32>,
    nexts: Vec<i32>,

    xs: Vec<f32>,
    ys: Vec<f32>,
    radii: Vec<f32>,
    indices: Vec<u32>,

    id_map: Vec<Uuid>,
}

struct ThreadLocalState {
    bitset: Vec<u32>,
    collisions: Vec<Uuid>,
}

impl PrecisionCollisionDetectionSimd {
    pub fn new(border: Border, grid_width: usize, grid_height: usize) -> Self {
        let cell_size_x = border.width() / grid_width as f32;
        let cell_size_y = border.height() / grid_height as f32;
        let cell_size = cell_size_x.max(cell_size_y);

        let total_cells = grid_width * grid_height;

        Self {
            border,
            grid_width,
            grid_height,
            cell_size,
            heads: vec![-1; total_cells],
            nexts: Vec::new(),
            xs: Vec::new(),
            ys: Vec::new(),
            radii: Vec::new(),
            indices: Vec::new(),
            id_map: Vec::new(),
        }
    }

    pub fn from_config(
        config: &crate::core::CollisionDetectionConfig,
        width: f32,
        height: f32,
    ) -> Self {
        let border = Border::new(width, height);
        let grid_size = (config.precision_max as f32).sqrt().ceil() as usize;
        Self::new(border, grid_size.max(1), grid_size.max(1))
    }

    #[inline]
    fn get_cell_bounds(&self, x: f32, y: f32, radius: f32) -> (usize, usize, usize, usize) {
        let min_x_idx = ((x - radius - self.border.minx) / self.cell_size).floor() as isize;
        let max_x_idx = ((x + radius - self.border.minx) / self.cell_size).floor() as isize;
        let min_y_idx = ((y - radius - self.border.miny) / self.cell_size).floor() as isize;
        let max_y_idx = ((y + radius - self.border.miny) / self.cell_size).floor() as isize;

        (
            min_x_idx.clamp(0, self.grid_width as isize - 1) as usize,
            max_x_idx.clamp(0, self.grid_width as isize - 1) as usize,
            min_y_idx.clamp(0, self.grid_height as isize - 1) as usize,
            max_y_idx.clamp(0, self.grid_height as isize - 1) as usize,
        )
    }

    #[inline]
    fn balls_collide_scalar(qx: f32, qy: f32, qr: f32, cx: f32, cy: f32, cr: f32) -> bool {
        let dx = qx - cx;
        let dy = qy - cy;
        let r_sum = qr + cr;
        dx * dx + dy * dy <= r_sum * r_sum
    }

    #[inline]
    fn balls_collide_simd_batch(qx: f32, qy: f32, qr: f32, cx: f32x8, cy: f32x8, cr: f32x8) -> u32 {
        let qx_vec = f32x8::splat(qx);
        let qy_vec = f32x8::splat(qy);
        let qr_vec = f32x8::splat(qr);

        let dx = qx_vec - cx;
        let dy = qy_vec - cy;
        let r_sum = qr_vec + cr;

        let dist_sq = dx * dx + dy * dy;
        let r_sum_sq = r_sum * r_sum;

        dist_sq.simd_le(r_sum_sq).to_bitmask()
    }

    fn process_query_with_state(
        &self,
        query: &dyn Ball,
        state: &mut ThreadLocalState,
    ) -> (Uuid, Vec<Uuid>) {
        let query_id = query.ball_id();
        let query_x = query.position().x;
        let query_y = query.position().y;
        let query_r = query.radius();

        let (min_x, max_x, min_y, max_y) = self.get_cell_bounds(query_x, query_y, query_r);

        state.bitset.fill(0);
        state.collisions.clear();

        let mut batch_node_indices = [0usize; 8];
        let mut batch_xs = [0.0f32; 8];
        let mut batch_ys = [0.0f32; 8];
        let mut batch_rs = [0.0f32; 8];

        for y in min_y..=max_y {
            let row_offset = y * self.grid_width;

            for x in min_x..=max_x {
                let cell_idx = row_offset + x;
                let mut node_idx = self.heads[cell_idx];

                while node_idx >= 0 {
                    let mut batch_count = 0;

                    while node_idx >= 0 && batch_count < 8 {
                        let ni = node_idx as usize;

                        batch_node_indices[batch_count] = ni;
                        batch_xs[batch_count] = self.xs[ni];
                        batch_ys[batch_count] = self.ys[ni];
                        batch_rs[batch_count] = self.radii[ni];
                        batch_count += 1;

                        node_idx = self.nexts[ni];
                    }

                    if batch_count == 0 {
                        continue;
                    }

                    if batch_count == 8 {
                        let cx = f32x8::new(batch_xs);
                        let cy = f32x8::new(batch_ys);
                        let cr = f32x8::new(batch_rs);

                        let mask =
                            Self::balls_collide_simd_batch(query_x, query_y, query_r, cx, cy, cr);

                        for i in 0..8 {
                            if (mask >> i) & 1 != 0 {
                                let ni = batch_node_indices[i];
                                let ball_index = self.indices[ni] as usize;

                                if let Some(&target_id) = self.id_map.get(ball_index) {
                                    if target_id == query_id {
                                        continue;
                                    }

                                    let word_idx = ball_index / 32;
                                    let bit_idx = ball_index % 32;

                                    if word_idx < state.bitset.len()
                                        && state.bitset[word_idx] & (1 << bit_idx) == 0
                                    {
                                        state.bitset[word_idx] |= 1 << bit_idx;
                                        state.collisions.push(target_id);
                                    }
                                }
                            }
                        }
                    } else {
                        for i in 0..batch_count {
                            if Self::balls_collide_scalar(
                                query_x,
                                query_y,
                                query_r,
                                batch_xs[i],
                                batch_ys[i],
                                batch_rs[i],
                            ) {
                                let ni = batch_node_indices[i];
                                let ball_index = self.indices[ni] as usize;

                                if let Some(&target_id) = self.id_map.get(ball_index) {
                                    if target_id == query_id {
                                        continue;
                                    }

                                    let word_idx = ball_index / 32;
                                    let bit_idx = ball_index % 32;

                                    if word_idx < state.bitset.len()
                                        && state.bitset[word_idx] & (1 << bit_idx) == 0
                                    {
                                        state.bitset[word_idx] |= 1 << bit_idx;
                                        state.collisions.push(target_id);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        (query_id, std::mem::take(&mut state.collisions))
    }

    fn process_query_scalar(&self, query: &dyn Ball) -> (Uuid, Vec<Uuid>) {
        let query_id = query.ball_id();
        let query_x = query.position().x;
        let query_y = query.position().y;
        let query_r = query.radius();

        let (min_x, max_x, min_y, max_y) = self.get_cell_bounds(query_x, query_y, query_r);

        let mut collisions = Vec::new();

        for y in min_y..=max_y {
            let row_offset = y * self.grid_width;

            for x in min_x..=max_x {
                let cell_idx = row_offset + x;
                let mut node_idx = self.heads[cell_idx];

                while node_idx >= 0 {
                    let ni = node_idx as usize;
                    let ball_index = self.indices[ni] as usize;

                    if let Some(&target_id) = self.id_map.get(ball_index) {
                        if target_id != query_id {
                            if Self::balls_collide_scalar(
                                query_x,
                                query_y,
                                query_r,
                                self.xs[ni],
                                self.ys[ni],
                                self.radii[ni],
                            ) {
                                collisions.push(target_id);
                            }
                        }
                    }

                    node_idx = self.nexts[ni];
                }
            }
        }

        if !collisions.is_empty() {
            collisions.sort_unstable_by_key(|&id| id);
            collisions.dedup();
        }

        (query_id, collisions)
    }
}

impl CollisionDetector for PrecisionCollisionDetectionSimd {
    fn detect_collisions(
        &mut self,
        query_balls: &[&dyn Ball],
        gallery_balls: &[&dyn Ball],
    ) -> CollisionResult {
        self.id_map.clear();
        self.id_map.reserve(gallery_balls.len());
        for ball in gallery_balls.iter() {
            self.id_map.push(ball.ball_id());
        }

        self.heads.fill(-1);
        self.nexts.clear();
        self.xs.clear();
        self.ys.clear();
        self.radii.clear();
        self.indices.clear();

        for (i, ball) in gallery_balls.iter().enumerate() {
            let bx = ball.position().x;
            let by = ball.position().y;
            let br = ball.radius();

            let (min_x, max_x, min_y, max_y) = self.get_cell_bounds(bx, by, br);

            for y in min_y..=max_y {
                let row_offset = y * self.grid_width;
                for x in min_x..=max_x {
                    let cell = row_offset + x;

                    let old_head = self.heads[cell];
                    self.heads[cell] = self.xs.len() as i32;

                    self.xs.push(bx);
                    self.ys.push(by);
                    self.radii.push(br);
                    self.indices.push(i as u32);
                    self.nexts.push(old_head);
                }
            }
        }

        let use_parallel = query_balls.len() >= PARALLEL_THRESHOLD;
        let bitset_words = (gallery_balls.len() + 31) / 32;

        let results: Vec<_> = if use_parallel {
            use rayon::prelude::*;
            query_balls
                .par_iter()
                .map_init(
                    || ThreadLocalState {
                        bitset: vec![0u32; bitset_words.max(1)],
                        collisions: Vec::with_capacity(32),
                    },
                    |state, &query| {
                        if state.bitset.len() < bitset_words {
                            state.bitset.resize(bitset_words, 0);
                        }
                        self.process_query_with_state(query, state)
                    },
                )
                .collect()
        } else {
            query_balls
                .iter()
                .map(|&query| self.process_query_scalar(query))
                .collect()
        };

        results.into_iter().filter(|(_, c)| !c.is_empty()).collect()
    }

    fn reset(&mut self) {}

    fn name(&self) -> &'static str {
        "precision_simd"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balls::FoodBall;

    #[test]
    fn test_v4_creation() {
        let border = Border::new(100.0, 100.0);
        let detector = PrecisionCollisionDetectionSimd::new(border, 10, 10);
        assert_eq!(detector.name(), "precision_simd");
        assert_eq!(detector.heads.len(), 100);
    }

    #[test]
    fn test_v4_detection() {
        let border = Border::new(100.0, 100.0);
        let mut detector = PrecisionCollisionDetectionSimd::new(border, 10, 10);

        let balls = vec![
            FoodBall::new(50.0, 50.0, 100.0),
            FoodBall::new(50.5, 50.0, 100.0),
            FoodBall::new(100.0, 100.0, 100.0),
        ];

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls[..], &balls_as_balls[..]);

        assert!(result.contains_key(&balls[0].ball_id()));
    }

    #[test]
    fn test_v4_many_balls() {
        let border = Border::new(100.0, 100.0);
        let mut detector = PrecisionCollisionDetectionSimd::new(border, 10, 10);

        let balls: Vec<_> = (0..100)
            .map(|i| {
                let x = (i % 10) as f32 * 10.0 + 5.0;
                let y = (i / 10) as f32 * 10.0 + 5.0;
                FoodBall::new(x, y, 100.0)
            })
            .collect();

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls[..], &balls_as_balls[..]);

        assert!(result.is_empty());
    }

    #[test]
    fn test_memory_reuse() {
        let border = Border::new(100.0, 100.0);
        let mut detector = PrecisionCollisionDetectionSimd::new(border, 10, 10);

        let balls = vec![FoodBall::new(50.0, 50.0, 100.0)];
        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();

        detector.detect_collisions(&balls_as_balls[..], &balls_as_balls[..]);

        let xs_capacity = detector.xs.capacity();
        let ys_capacity = detector.ys.capacity();

        detector.detect_collisions(&balls_as_balls[..], &balls_as_balls[..]);

        assert_eq!(detector.xs.capacity(), xs_capacity);
        assert_eq!(detector.ys.capacity(), ys_capacity);
    }

    #[test]
    fn test_large_ball_cross_cell_collision() {
        let border = Border::new(100.0, 100.0);
        let mut detector = PrecisionCollisionDetectionSimd::new(border, 4, 4);

        let large_ball = FoodBall::new(50.0, 50.0, 10000.0);
        let small_ball = FoodBall::new(30.0, 50.0, 100.0);

        let balls_as_balls: Vec<&dyn Ball> = vec![&large_ball, &small_ball];

        let result = detector.detect_collisions(&balls_as_balls[..], &balls_as_balls[..]);

        let distance = 50.0 - 30.0;
        let r1 = large_ball.radius();
        let r2 = small_ball.radius();
        let should_collide = distance < r1 + r2;

        if should_collide {
            assert!(
                result.contains_key(&small_ball.ball_id()),
                "Small ball should detect collision with large ball (distance={}, r1={}, r2={})",
                distance,
                r1,
                r2
            );
        }
    }

    #[test]
    fn test_scalar_collision_check() {
        assert!(PrecisionCollisionDetectionSimd::balls_collide_scalar(
            50.0, 50.0, 100.0, 50.5, 50.0, 100.0,
        ));

        assert!(!PrecisionCollisionDetectionSimd::balls_collide_scalar(
            50.0, 50.0, 5.0, 100.0, 100.0, 5.0,
        ));
    }

    #[test]
    fn test_simd_batch_collision() {
        let cx = f32x8::new([50.5, 200.0, 50.0, 50.0, 50.0, 50.0, 50.0, 50.0]);
        let cy = f32x8::new([50.0, 200.0, 50.0, 50.0, 50.0, 50.0, 50.0, 50.0]);
        let cr = f32x8::new([100.0, 5.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0]);

        let mask = PrecisionCollisionDetectionSimd::balls_collide_simd_batch(
            50.0, 50.0, 100.0, cx, cy, cr,
        );

        assert_eq!(mask & 1, 1);
        assert_eq!((mask >> 1) & 1, 0);
        assert_eq!((mask >> 2) & 1, 1);
    }

    #[test]
    fn test_soa_layout() {
        let border = Border::new(100.0, 100.0);
        let mut detector = PrecisionCollisionDetectionSimd::new(border, 2, 2);

        let balls = vec![
            FoodBall::new(25.0, 25.0, 100.0),
            FoodBall::new(75.0, 75.0, 100.0),
        ];

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        detector.detect_collisions(&balls_as_balls[..], &balls_as_balls[..]);

        assert_eq!(detector.xs.len(), detector.ys.len());
        assert_eq!(detector.xs.len(), detector.radii.len());
        assert_eq!(detector.xs.len(), detector.indices.len());
        assert_eq!(detector.xs.len(), detector.nexts.len());
    }
}
