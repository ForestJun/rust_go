//! # Spore ball implementation
//!
//! Spore balls are ejected by clone balls and can push thorns balls.

use crate::balls::{Ball, BallType, BaseBall, Vec2};
use crate::core::Border;
use uuid::Uuid;

/// Spore ball - ejected by players, can push thorns
#[derive(Debug, Clone)]
pub struct SporeBall {
    /// Base ball properties
    pub base: BaseBall,

    /// Player/team that owns this spore
    pub owner_id: Option<Uuid>,

    /// Remaining lifetime (frames)
    pub lifetime: usize,

    /// Initial velocity magnitude for linear decay
    pub initial_speed: f32,

    /// Frames remaining for velocity decay
    pub velocity_decay_frames: usize,
}

impl SporeBall {
    /// Create a new spore ball
    pub fn new(x: f32, y: f32, velocity: Vec2, owner_id: Option<Uuid>) -> Self {
        let mut base = BaseBall::new(BallType::Spore, x, y, 1400.0);
        let initial_speed = velocity.magnitude();
        base.velocity = velocity;
        Self {
            base,
            owner_id,
            lifetime: 20000, // 20000 frames lifetime to prevent disappearing
            initial_speed,
            velocity_decay_frames: 20, // Game: decay to 0 in 20 frames
        }
    }

    /// Create a spore ball ejected from a position
    pub fn ejected(from: Vec2, direction: Vec2, owner_id: Uuid) -> Self {
        // Game: spore initial speed is 30
        let speed = 30.0;
        let velocity = if direction.magnitude() > 0.01 {
            direction.normalize() * speed
        } else {
            Vec2::new(speed, 0.0)
        };
        let position = from + velocity.normalize() * 0.5; // Start slightly ahead
        Self::new(position.x, position.y, velocity, Some(owner_id))
    }

    /// Create a spore ball ejected from the edge of a clone ball
    /// Game: position = clone_position + direction * (clone_radius + spore_radius)
    pub fn ejected_from_edge(
        clone_position: Vec2,
        clone_radius: f32,
        direction: Vec2,
        owner_id: Uuid,
    ) -> Self {
        // Game: spore initial speed is 30
        let speed = 30.0;
        let velocity = if direction.magnitude() > 0.01 {
            direction.normalize() * speed
        } else {
            Vec2::new(speed, 0.0)
        };

        // Calculate spore radius from score (1400)
        // radius = sqrt((score / 100) * 0.042 + 0.15)
        const SPORE_SCORE: f32 = 1400.0;
        let spore_radius = ((SPORE_SCORE / 100.0) * 0.042 + 0.15).sqrt();

        // Game: position = clone_position + direction * (clone_radius + spore_radius)
        let eject_dir = velocity.normalize();
        let position = clone_position + eject_dir * (clone_radius + spore_radius);

        Self::new(position.x, position.y, velocity, Some(owner_id))
    }

    /// Check if this spore is expired
    pub fn is_expired(&self) -> bool {
        self.lifetime == 0
    }

    /// Decay the spore lifetime
    pub fn decay(&mut self) {
        self.lifetime = self.lifetime.saturating_sub(1);
    }
}

impl Ball for SporeBall {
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
        BallType::Spore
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

        // Game: linear decay from initial_speed to 0 over 20 frames
        if self.velocity_decay_frames > 0 {
            let ratio = self.velocity_decay_frames as f32 / 20.0;
            let current_speed = self.initial_speed * ratio;
            if self.base.velocity.magnitude() > 0.01 {
                self.base.velocity = self.base.velocity.normalize() * current_speed;
            }
            self.velocity_decay_frames = self.velocity_decay_frames.saturating_sub(1);
        } else {
            self.base.velocity = Vec2::zeros();
        }

        self.move_by(DT);
        self.check_border(border);

        // Decay lifetime
        self.decay();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spore_ball_creation() {
        let ball = SporeBall::new(50.0, 50.0, Vec2::new(1.0, 0.0), None);
        assert_eq!(ball.score(), 1400.0);
        assert_eq!(ball.ball_type(), BallType::Spore);
        assert_eq!(ball.lifetime, 200);
    }

    #[test]
    fn test_spore_ball_ejected() {
        let from = Vec2::new(50.0, 50.0);
        let direction = Vec2::new(1.0, 0.0);
        let owner_id = Uuid::new_v4();
        let ball = SporeBall::ejected(from, direction, owner_id);

        assert_eq!(ball.owner_id, Some(owner_id));
        // Should start ahead of the source position
        assert!(ball.position().x > 50.0);
    }

    #[test]
    fn test_spore_ball_decay() {
        let mut ball = SporeBall::new(50.0, 50.0, Vec2::new(1.0, 0.0), None);
        assert!(!ball.is_expired());

        for _ in 0..200 {
            ball.decay();
        }
        assert!(ball.is_expired());
    }

    #[test]
    fn test_spore_ball_step() {
        let mut ball = SporeBall::new(50.0, 50.0, Vec2::new(1.0, 0.0), None);
        let border = Border::new(100.0, 100.0);

        let initial_x = ball.position().x;
        ball.step(&border);

        // Should have moved
        assert!(ball.position().x > initial_x);
        // Should have decayed
        assert_eq!(ball.lifetime, 199);
    }

    #[test]
    fn test_spore_ball_friction() {
        let mut ball = SporeBall::new(50.0, 50.0, Vec2::new(1.0, 0.0), None);
        let border = Border::new(100.0, 100.0);

        let initial_speed = ball.velocity().magnitude();

        // Step a few times to see velocity decay
        for _ in 0..5 {
            ball.step(&border);
        }
        let after_speed = ball.velocity().magnitude();

        // After 5 steps: ratio = 16/20 = 0.80, speed should be 0.80
        assert!(after_speed < initial_speed);
        assert!((after_speed - 0.80).abs() < 0.01);
    }
}
