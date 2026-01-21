//! # Ball trait and base structures

use crate::balls::Vec2;
use crate::core::Border;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Ball type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BallType {
    /// Food ball
    Food,
    /// Thorns ball
    Thorns,
    /// Spore ball
    Spore,
    /// Clone ball (player)
    Clone,
}

/// Base ball structure with common properties
#[derive(Debug, Clone)]
pub struct BaseBall {
    /// Unique ball identifier
    pub id: Uuid,

    /// Ball type
    pub ball_type: BallType,

    /// Position
    pub position: Vec2,

    /// Score (determines radius)
    pub score: f32,

    /// Radius (derived from score)
    pub radius: f32,

    /// Velocity vector
    pub velocity: Vec2,

    /// Creation frame
    pub created_at: usize,
}

impl BaseBall {
    /// Create a new base ball
    pub fn new(ball_type: BallType, x: f32, y: f32, score: f32) -> Self {
        let radius = super::score_to_radius(score);
        Self {
            id: Uuid::new_v4(),
            ball_type,
            position: Vec2::new(x, y),
            score,
            radius,
            velocity: Vec2::zeros(),
            created_at: 0,
        }
    }

    /// Update radius based on current score
    pub fn update_radius(&mut self) {
        self.radius = super::score_to_radius(self.score);
    }

    /// Set score and update radius
    pub fn set_score(&mut self, score: f32) {
        self.score = score;
        self.update_radius();
    }

    /// Get distance to another ball
    pub fn distance_to(&self, other: &Vec2) -> f32 {
        (self.position - other).magnitude()
    }

    /// Check if this ball covers another ball (for collision detection)
    /// Returns true if the two balls intersect (either radius > distance)
    pub fn judge_cover(&self, other: &BaseBall) -> bool {
        let distance = self.distance_to(&other.position);
        // Game logic: balls collide if either radius > distance
        self.radius > distance || other.radius > distance
    }

    /// Check if a point is within this ball
    pub fn contains_point(&self, x: f32, y: f32) -> bool {
        let dx = self.position.x - x;
        let dy = self.position.y - y;
        (dx * dx + dy * dy) <= self.radius * self.radius
    }

    /// Clamp position to border considering radius
    /// Ensures the ball's edge (center + radius) stays within border
    pub fn check_border(&mut self, border: &Border) {
        self.position.x = border.clamp_x_with_radius(self.position.x, self.radius);
        self.position.y = border.clamp_y_with_radius(self.position.y, self.radius);
    }

    /// Move ball by velocity
    pub fn move_by(&mut self, duration: f32) {
        self.position += self.velocity * duration;
    }

    /// Move ball in direction
    pub fn move_toward(&mut self, direction: Vec2, duration: f32) {
        if direction.magnitude() > 0.0 {
            let norm_dir = direction.normalize();
            self.position += norm_dir * duration;
        }
    }
}

/// Ball trait - all ball types must implement this
pub trait Ball: Send + Sync {
    /// Get ball position
    fn position(&self) -> Vec2;

    /// Get ball radius
    fn radius(&self) -> f32;

    /// Get ball score
    fn score(&self) -> f32;

    /// Get ball ID
    fn ball_id(&self) -> Uuid;

    /// Get ball type
    fn ball_type(&self) -> BallType;

    /// Set ball position
    fn set_position(&mut self, x: f32, y: f32);

    /// Set ball score (updates radius)
    fn set_score(&mut self, score: f32);

    /// Add to score
    fn add_score(&mut self, delta: f32) {
        self.set_score(self.score() + delta);
    }

    /// Check and clamp to border
    fn check_border(&mut self, border: &Border);

    /// Judge if this ball collides with another (balls intersect)
    fn judge_cover(&self, other: &dyn Ball) -> bool {
        let distance = (self.position() - other.position()).magnitude();
        // Game logic: balls collide if either radius > distance
        self.radius() > distance || other.radius() > distance
    }

    /// Get velocity (default: zero vector)
    fn velocity(&self) -> Vec2 {
        Vec2::new(0.0, 0.0)
    }

    /// Move ball (default: no-op for static balls)
    fn move_by(&mut self, _duration: f32) {}

    /// Step/update logic (default: no-op)
    fn step(&mut self, _border: &Border) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base_ball_creation() {
        let ball = BaseBall::new(BallType::Food, 50.0, 50.0, 100.0);
        assert_eq!(ball.ball_type, BallType::Food);
        assert_eq!(ball.score, 100.0);
        assert!((ball.radius - 0.438).abs() < 0.01);
    }

    #[test]
    fn test_base_ball_score_update() {
        let mut ball = BaseBall::new(BallType::Food, 50.0, 50.0, 100.0);
        ball.set_score(200.0);
        assert_eq!(ball.score, 200.0);
        // For score 200: radius = sqrt(0.234) ≈ 0.48
        assert!((ball.radius - 0.48).abs() < 0.01);
    }

    #[test]
    fn test_base_ball_border() {
        let mut ball = BaseBall::new(BallType::Food, -10.0, 150.0, 100.0);
        let border = Border::new(100.0, 100.0);
        ball.check_border(&border);
        assert!(ball.position.x >= 0.0);
        assert!(ball.position.x <= 100.0);
        assert!(ball.position.y >= 0.0);
        assert!(ball.position.y <= 100.0);
    }

    #[test]
    fn test_judge_cover() {
        // Need a larger score for big_ball to cover distance ~1.41
        // For distance 1.41: need score where radius > 1.41
        // sqrt((score/100)*0.042 + 0.15) > 1.41
        // (score/100)*0.042 + 0.15 > 2.0
        // score > 4400
        let big_ball = BaseBall::new(BallType::Clone, 50.0, 50.0, 5000.0);
        let small_ball = BaseBall::new(BallType::Food, 51.0, 51.0, 100.0);
        // judge_cover is symmetric collision detection - both should return true
        assert!(big_ball.judge_cover(&small_ball));
        assert!(small_ball.judge_cover(&big_ball));
    }
}
