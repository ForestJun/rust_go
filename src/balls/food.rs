//! # Food ball implementation
//!
//! Food balls are static resources that clone balls can eat to grow.

use crate::balls::{Ball, BallType, BaseBall, Vec2};
use crate::core::Border;
use uuid::Uuid;

/// Food ball - static, edible ball
#[derive(Debug, Clone)]
pub struct FoodBall {
    /// Base ball properties
    pub base: BaseBall,
}

impl FoodBall {
    /// Create a new food ball
    pub fn new(x: f32, y: f32, score: f32) -> Self {
        Self {
            base: BaseBall::new(BallType::Food, x, y, score),
        }
    }

    /// Create a food ball with random position within border
    pub fn random(border: &Border, score_min: f32, score_max: f32) -> Self {
        use rand::Rng;
        let mut rng = rand::rng();
        let x = rng.random_range(border.minx..=border.maxx);
        let y = rng.random_range(border.miny..=border.maxy);
        let score = rng.random_range(score_min..=score_max);
        Self::new(x, y, score)
    }

    /// Create multiple food balls
    pub fn create_multiple(
        count: usize,
        border: &Border,
        score_min: f32,
        score_max: f32,
    ) -> Vec<Self> {
        (0..count)
            .map(|_| Self::random(border, score_min, score_max))
            .collect()
    }
}

impl Ball for FoodBall {
    fn position(&self) -> Vec2 {
        self.base.position
    }

    fn radius(&self) -> f32 {
        self.base.radius
    }

    fn score(&self) -> f32 {
        self.base.score
    }

    fn ball_id(&self) -> Uuid {
        self.base.id
    }

    fn ball_type(&self) -> BallType {
        BallType::Food
    }

    fn set_position(&mut self, x: f32, y: f32) {
        self.base.position = Vec2::new(x, y);
    }

    fn set_score(&mut self, score: f32) {
        self.base.set_score(score);
    }

    fn check_border(&mut self, border: &Border) {
        self.base.check_border(border);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_food_ball_creation() {
        let ball = FoodBall::new(50.0, 50.0, 100.0);
        assert_eq!(ball.score(), 100.0);
        assert_eq!(ball.ball_type(), BallType::Food);
    }

    #[test]
    fn test_food_ball_random() {
        let border = Border::new(100.0, 100.0);
        let ball = FoodBall::random(&border, 100.0, 100.0);
        assert!(ball.position().x >= 0.0 && ball.position().x <= 100.0);
        assert!(ball.position().y >= 0.0 && ball.position().y <= 100.0);
        assert_eq!(ball.score(), 100.0);
    }

    #[test]
    fn test_food_ball_multiple() {
        let border = Border::new(100.0, 100.0);
        let balls = FoodBall::create_multiple(10, &border, 100.0, 100.0);
        assert_eq!(balls.len(), 10);
    }
}
