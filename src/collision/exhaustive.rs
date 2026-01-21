//! # Exhaustive collision detection
//!
//! Simple O(n²) algorithm that checks all pairs.

use crate::balls::Ball;
use crate::collision::{CollisionDetector, CollisionResult, balls_collide};
use std::collections::HashMap;

/// Exhaustive collision detection - checks all pairs
#[derive(Debug, Clone)]
pub struct ExhaustiveCollisionDetection;

impl ExhaustiveCollisionDetection {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ExhaustiveCollisionDetection {
    fn default() -> Self {
        Self::new()
    }
}

impl CollisionDetector for ExhaustiveCollisionDetection {
    fn detect_collisions(
        &mut self,
        query_balls: &[&dyn Ball],
        gallery_balls: &[&dyn Ball],
    ) -> CollisionResult {
        let mut result = HashMap::new();

        for query in query_balls.iter() {
            let mut collisions = Vec::new();
            let query_id = query.ball_id();

            for gallery in gallery_balls.iter() {
                // Skip self
                if query_id == gallery.ball_id() {
                    continue;
                }

                if balls_collide(*query, *gallery) {
                    collisions.push(gallery.ball_id());
                }
            }

            if !collisions.is_empty() {
                result.insert(query_id, collisions);
            }
        }

        result
    }

    fn reset(&mut self) {
        // Nothing to reset
    }

    fn name(&self) -> &'static str {
        "exhaustive"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balls::{FoodBall, Ball};

    #[test]
    fn test_exhaustive_detection() {
        let mut detector = ExhaustiveCollisionDetection::new();

        let balls = vec![
            FoodBall::new(50.0, 50.0, 100.0),
            FoodBall::new(50.5, 50.0, 100.0), // Collides with first
            FoodBall::new(100.0, 100.0, 100.0), // Far away
        ];

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls, &balls_as_balls);

        // First ball should collide with second
        let first_collisions = result.get(&balls[0].ball_id());
        assert!(first_collisions.is_some());
        assert!(first_collisions.unwrap().contains(&balls[1].ball_id()));
    }

    #[test]
    fn test_exhaustive_no_collisions() {
        let mut detector = ExhaustiveCollisionDetection::new();

        let balls = vec![
            FoodBall::new(0.0, 0.0, 100.0),
            FoodBall::new(100.0, 100.0, 100.0),
        ];

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls, &balls_as_balls);
        assert!(result.is_empty());
    }

    #[test]
    fn test_exhaustive_self_skipped() {
        let mut detector = ExhaustiveCollisionDetection::new();

        let balls = vec![FoodBall::new(50.0, 50.0, 100.0)];

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls, &balls_as_balls);

        // Should not collide with self
        assert!(result.is_empty());
    }
}
