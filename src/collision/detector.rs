//! # Collision detector trait and common types

use crate::balls::Ball;
use std::collections::HashMap;
use uuid::Uuid;

/// Result of collision detection
pub type CollisionResult = HashMap<Uuid, Vec<Uuid>>;

/// Collision detector trait
pub trait CollisionDetector: Send + Sync {
    /// Detect collisions between query balls and gallery balls
    ///
    /// Returns a map where keys are query ball IDs and values are lists of
    /// gallery ball IDs that the query ball collides with.
    fn detect_collisions(
        &mut self,
        query_balls: &[&dyn Ball],
        gallery_balls: &[&dyn Ball],
    ) -> CollisionResult;

    /// Reset the detector state (for rebuilding spatial structures)
    fn reset(&mut self);

    /// Get the name of this detector
    fn name(&self) -> &'static str;
}

/// Check if two balls collide (circle-circle intersection)
pub fn balls_collide(a: &dyn Ball, b: &dyn Ball) -> bool {
    let dx = a.position().x - b.position().x;
    let dy = a.position().y - b.position().y;
    let distance_squared = dx * dx + dy * dy;
    let radii_sum = a.radius() + b.radius();
    distance_squared < radii_sum * radii_sum
}

/// Check if ball A can eat ball B
/// Game logic: A can eat B if A's score > eat_ratio * B's score
pub fn can_eat(eater: &dyn Ball, eaten: &dyn Ball, eat_ratio: f32) -> bool {
    // Score condition
    if eater.score() <= eat_ratio * eaten.score() {
        return false;
    }

    // Position condition: center of eaten must be inside eater
    // Game: "when the centers of the two balls overlap" -> distance < eater.radius
    // Modified: Relaxed to allow eating when centers are close, even if not strictly inside
    // distance < eater.radius + eaten.radius * 0.65
    let dx = eater.position().x - eaten.position().x;
    let dy = eater.position().y - eaten.position().y;
    let dist = (dx * dx + dy * dy).sqrt();

    dist < eater.radius() + eaten.radius() * 0.65
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balls::{BallType, FoodBall};
    use nalgebra::Vector2;

    #[test]
    fn test_balls_collide() {
        let ball1 = FoodBall::new(50.0, 50.0, 1000.0); // radius ≈ 0.755
        let ball2 = FoodBall::new(50.5, 50.0, 1000.0);

        assert!(balls_collide(&ball1, &ball2));
    }

    #[test]
    fn test_balls_not_collide() {
        let ball1 = FoodBall::new(50.0, 50.0, 100.0); // radius ≈ 0.438
        let ball2 = FoodBall::new(60.0, 50.0, 100.0);

        assert!(!balls_collide(&ball1, &ball2));
    }

    #[test]
    fn test_can_eat() {
        let big_ball = FoodBall::new(50.0, 50.0, 2000.0); // radius ≈ 1.044
        let small_ball = FoodBall::new(50.5, 50.0, 100.0); // radius ≈ 0.438

        assert!(can_eat(&big_ball, &small_ball, 1.3));
        assert!(!can_eat(&small_ball, &big_ball, 1.3));
    }
}
