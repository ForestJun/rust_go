//! # Thorns ball implementation
//!
//! Thorns balls are obstacles that cause clone balls to split when hit.

use crate::balls::{Ball, BallType, BaseBall, Vec2};
use crate::core::Border;
use uuid::Uuid;

/// Thorns ball - dangerous obstacle that can be moved by spores
#[derive(Debug, Clone)]
pub struct ThornsBall {
    /// Base ball properties
    pub base: BaseBall,

    /// Whether this thorns ball is currently being pushed
    pub being_pushed: bool,

    /// Push decay timer
    pub push_decay: usize,

    /// Initial push direction for linear decay
    pub push_direction: Vec2,

    /// Game: initial push speed is 10
    pub push_speed: f32,
}

impl ThornsBall {
    /// Create a new thorns ball
    pub fn new(x: f32, y: f32, score: f32) -> Self {
        Self {
            base: BaseBall::new(BallType::Thorns, x, y, score),
            being_pushed: false,
            push_decay: 0,
            push_direction: Vec2::new(1.0, 0.0),
            push_speed: 0.0,
        }
    }

    /// Create a thorns ball with random position
    pub fn random(border: &Border, score_min: f32, score_max: f32) -> Self {
        use rand::Rng;
        let mut rng = rand::rng();
        let x = rng.random_range(border.minx..=border.maxx);
        let y = rng.random_range(border.miny..=border.maxy);
        let score = rng.random_range(score_min..=score_max);
        Self::new(x, y, score)
    }

    /// Apply push velocity (from spore collision)
    /// Game: when spore hits thorns, thorns gets speed 10 in spore direction
    pub fn apply_push(&mut self, spore_direction: Vec2) {
        self.being_pushed = true;
        self.push_decay = 20; // Game: decay to 0 in 20 frames
        self.push_speed = 10.0; // Game: eat_spore_vel_init = 10
        self.push_direction = if spore_direction.magnitude() > 0.01 {
            spore_direction.normalize()
        } else {
            Vec2::new(1.0, 0.0)
        };
    }

    /// Get the minimum score for this ball type
    pub fn min_score() -> f32 {
        10000.0
    }

    /// Get the maximum score for this ball type
    pub fn max_score() -> f32 {
        15000.0
    }
}

impl Ball for ThornsBall {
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
        BallType::Thorns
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

    fn velocity(&self) -> Vec2 {
        self.base.velocity
    }

    fn move_by(&mut self, duration: f32) {
        self.base.move_by(duration);
    }

    fn step(&mut self, border: &Border) {
        // Game runs at 20 FPS, so dt = 0.05 seconds per frame
        const DT: f32 = 0.05;

        // Game: linear decay from push_speed to 0 over 20 frames
        if self.being_pushed {
            if self.push_decay > 0 {
                let ratio = self.push_decay as f32 / 20.0;
                let current_speed = self.push_speed * ratio;
                self.base.velocity = self.push_direction * current_speed;
                self.push_decay -= 1;
            } else {
                self.being_pushed = false;
                self.base.velocity = Vec2::zeros();
            }
            self.move_by(DT);
            self.check_border(border);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_thorns_ball_creation() {
        let ball = ThornsBall::new(50.0, 50.0, 10000.0);
        assert_eq!(ball.score(), 10000.0);
        assert_eq!(ball.ball_type(), BallType::Thorns);
        assert!(!ball.being_pushed);
    }

    #[test]
    fn test_thorns_ball_push() {
        let mut ball = ThornsBall::new(50.0, 50.0, 10000.0);
        ball.apply_push(Vec2::new(1.0, 0.0));
        assert!(ball.being_pushed);
        assert_eq!(ball.push_decay, 20);
    }

    #[test]
    fn test_thorns_ball_step() {
        let mut ball = ThornsBall::new(50.0, 50.0, 10000.0);
        let border = Border::new(100.0, 100.0);

        ball.apply_push(Vec2::new(1.0, 0.0));
        let initial_x = ball.position().x;

        // Step a few times
        for _ in 0..5 {
            ball.step(&border);
        }

        // Should have moved
        assert!(ball.position().x > initial_x);
        assert!(ball.being_pushed);

        // Step until decay
        for _ in 0..20 {
            ball.step(&border);
        }

        assert!(!ball.being_pushed);
    }
}
