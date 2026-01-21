//! # Optimized Precision collision detection
//!
//! Key optimizations over base precision:
//! - Pre-allocated vectors (zero allocation per frame after warmup)
//! - Inline distance checks with AABB early exit
//! - Avoid HashMap overhead with flat Vec-based storage
//! - Cache-friendly row storage

use crate::balls::Ball;
use crate::collision::{CollisionDetector, CollisionResult};
use crate::core::Border;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug)]
pub struct Precision {
    border: Border,
    precision: usize,
    inv_width: f32,

    row_starts: Vec<u32>,
    row_data: Vec<(u32, f32)>,
    id_map: Vec<Uuid>,
    temp_counts: Vec<u32>,
}

impl Precision {
    pub fn new(border: Border, precision: usize) -> Self {
        Self {
            inv_width: precision as f32 / border.width(),
            border,
            precision,
            row_starts: vec![0; precision + 1],
            row_data: Vec::new(),
            id_map: Vec::new(),
            temp_counts: vec![0; precision],
        }
    }

    pub fn from_config(
        config: &crate::core::CollisionDetectionConfig,
        width: f32,
        height: f32,
    ) -> Self {
        let border = Border::new(width, height);
        Self::new(border, config.precision_max)
    }

    #[inline(always)]
    fn get_row(&self, x: f32) -> usize {
        let rel_x = x - self.border.minx;
        let row = (rel_x * self.inv_width) as isize;
        row.clamp(0, self.precision as isize - 1) as usize
    }

    #[inline(always)]
    fn balls_collide_fast(qx: f32, qy: f32, qr: f32, cx: f32, cy: f32, cr: f32) -> bool {
        let dx = qx - cx;
        let dy = qy - cy;
        let r_sum = qr + cr;

        if dx.abs() > r_sum {
            return false;
        }
        if dy.abs() > r_sum {
            return false;
        }

        dx * dx + dy * dy <= r_sum * r_sum
    }

    fn build_index(&mut self, gallery_balls: &[&dyn Ball]) {
        let n = gallery_balls.len();

        self.id_map.clear();
        self.id_map.reserve(n);

        self.temp_counts.fill(0);

        for ball in gallery_balls.iter() {
            self.id_map.push(ball.ball_id());
            let row = self.get_row(ball.position().x);
            self.temp_counts[row] += 1;
        }

        self.row_starts[0] = 0;
        for i in 0..self.precision {
            self.row_starts[i + 1] = self.row_starts[i] + self.temp_counts[i];
            self.temp_counts[i] = 0;
        }

        let total = self.row_starts[self.precision] as usize;
        self.row_data.clear();
        self.row_data.resize(total, (0, 0.0));

        for (idx, ball) in gallery_balls.iter().enumerate() {
            let row = self.get_row(ball.position().x);
            let base = self.row_starts[row] as usize;
            let offset = self.temp_counts[row] as usize;
            self.row_data[base + offset] = (idx as u32, ball.position().y);
            self.temp_counts[row] += 1;
        }

        for row in 0..self.precision {
            let start = self.row_starts[row] as usize;
            let end = self.row_starts[row + 1] as usize;
            self.row_data[start..end].sort_unstable_by(|a, b| {
                a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)
            });
        }
    }

    #[inline]
    fn binary_search_ge(&self, row: usize, target: f32) -> usize {
        let start = self.row_starts[row] as usize;
        let end = self.row_starts[row + 1] as usize;
        let data = &self.row_data[start..end];

        let mut left = 0;
        let mut right = data.len();

        while left < right {
            let mid = left + (right - left) / 2;
            if data[mid].1 < target {
                left = mid + 1;
            } else {
                right = mid;
            }
        }

        start + left
    }

    fn query_single(&self, query: &dyn Ball, gallery_balls: &[&dyn Ball]) -> (Uuid, Vec<Uuid>) {
        let query_id = query.ball_id();
        let qx = query.position().x;
        let qy = query.position().y;
        let qr = query.radius();

        let left_y = qy - qr;
        let right_y = qy + qr;

        let top_row = self.get_row(qx - qr);
        let bottom_row = self.get_row(qx + qr);

        let mut collisions = Vec::new();

        for row in top_row..=bottom_row {
            let start_pos = self.binary_search_ge(row, left_y);
            let row_end = self.row_starts[row + 1] as usize;

            for i in start_pos..row_end {
                let (idx, y) = self.row_data[i];
                if y > right_y {
                    break;
                }

                let idx = idx as usize;
                if let Some(candidate) = gallery_balls.get(idx) {
                    let target_id = self.id_map[idx];
                    if target_id == query_id {
                        continue;
                    }

                    if Self::balls_collide_fast(
                        qx,
                        qy,
                        qr,
                        candidate.position().x,
                        candidate.position().y,
                        candidate.radius(),
                    ) {
                        collisions.push(target_id);
                    }
                }
            }
        }

        (query_id, collisions)
    }
}

impl CollisionDetector for Precision {
    fn detect_collisions(
        &mut self,
        query_balls: &[&dyn Ball],
        gallery_balls: &[&dyn Ball],
    ) -> CollisionResult {
        if gallery_balls.is_empty() || query_balls.is_empty() {
            return HashMap::new();
        }

        self.build_index(gallery_balls);

        let results: Vec<_> = query_balls
            .iter()
            .map(|&query| self.query_single(query, gallery_balls))
            .collect();

        results.into_iter().filter(|(_, c)| !c.is_empty()).collect()
    }

    fn reset(&mut self) {}

    fn name(&self) -> &'static str {
        "precision_optimized"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balls::FoodBall;

    #[test]
    fn test_creation() {
        let border = Border::new(100.0, 100.0);
        let detector = Precision::new(border, 50);
        assert_eq!(detector.name(), "precision_optimized");
    }

    #[test]
    fn test_detection() {
        let border = Border::new(100.0, 100.0);
        let mut detector = Precision::new(border, 50);

        let balls = vec![
            FoodBall::new(50.0, 50.0, 100.0),
            FoodBall::new(50.5, 50.0, 100.0),
            FoodBall::new(100.0, 100.0, 100.0),
        ];

        let balls_ref: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_ref, &balls_ref);

        assert!(result.contains_key(&balls[0].ball_id()));
    }

    #[test]
    fn test_many_balls() {
        let border = Border::new(100.0, 100.0);
        let mut detector = Precision::new(border, 20);

        let balls: Vec<_> = (0..100)
            .map(|i| {
                let x = (i % 10) as f32 * 10.0 + 5.0;
                let y = (i / 10) as f32 * 10.0 + 5.0;
                FoodBall::new(x, y, 100.0)
            })
            .collect();

        let balls_ref: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_ref, &balls_ref);

        assert!(result.is_empty());
    }

    #[test]
    fn test_memory_reuse() {
        let border = Border::new(100.0, 100.0);
        let mut detector = Precision::new(border, 50);

        let balls = vec![FoodBall::new(50.0, 50.0, 100.0)];
        let balls_ref: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();

        detector.detect_collisions(&balls_ref, &balls_ref);

        let row_data_capacity = detector.row_data.capacity();
        let id_map_capacity = detector.id_map.capacity();

        detector.detect_collisions(&balls_ref, &balls_ref);

        assert_eq!(detector.row_data.capacity(), row_data_capacity);
        assert_eq!(detector.id_map.capacity(), id_map_capacity);
    }

    #[test]
    fn test_aabb_early_exit() {
        assert!(!Precision::balls_collide_fast(
            0.0, 0.0, 5.0, 100.0, 100.0, 5.0,
        ));

        assert!(Precision::balls_collide_fast(
            50.0, 50.0, 100.0, 50.5, 50.0, 100.0,
        ));
    }
}
