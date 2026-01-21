//! # Manager trait and base implementation

use crate::balls::Ball;
use crate::core::Border;
use std::collections::HashMap;
use uuid::Uuid;

/// Base manager implementation using a HashMap
#[derive(Debug, Clone)]
pub struct ManagerBase<B: Ball + Clone> {
    balls: HashMap<Uuid, B>,
}

impl<B: Ball + Clone> Default for ManagerBase<B> {
    fn default() -> Self {
        Self {
            balls: HashMap::new(),
        }
    }
}

impl<B: Ball + Clone> ManagerBase<B> {
    /// Add a ball to the manager
    pub fn add_ball(&mut self, ball: B) {
        self.balls.insert(ball.ball_id(), ball);
    }

    /// Remove a ball by ID
    pub fn remove_ball(&mut self, ball_id: Uuid) -> Option<B> {
        self.balls.remove(&ball_id)
    }

    /// Get a ball by ID
    pub fn get_ball(&self, ball_id: Uuid) -> Option<&B> {
        self.balls.get(&ball_id)
    }

    /// Get a mutable reference to a ball by ID
    pub fn get_ball_mut(&mut self, ball_id: Uuid) -> Option<&mut B> {
        self.balls.get_mut(&ball_id)
    }

    /// Get all balls
    pub fn get_all_balls(&self) -> Vec<&B> {
        self.balls.values().collect()
    }

    /// Get all balls as mutable references
    pub fn get_all_balls_mut(&mut self) -> Vec<&mut B> {
        self.balls.values_mut().collect()
    }

    /// Get the number of balls
    pub fn ball_count(&self) -> usize {
        self.balls.len()
    }

    /// Clear all balls
    pub fn clear(&mut self) {
        self.balls.clear();
    }

    /// Step all balls (default implementation)
    pub fn step_balls(&mut self, border: &Border) {
        for ball in self.get_all_balls_mut() {
            ball.step(border);
        }
    }
}

/// Manager trait for all ball managers
pub trait Manager {
    type BallType: Ball;

    /// Add a ball to the manager
    fn add_ball(&mut self, ball: Self::BallType);

    /// Remove a ball by ID
    fn remove_ball(&mut self, ball_id: Uuid) -> Option<Self::BallType>;

    /// Get a ball by ID
    fn get_ball(&self, ball_id: Uuid) -> Option<&Self::BallType>;

    /// Get a mutable reference to a ball by ID
    fn get_ball_mut(&mut self, ball_id: Uuid) -> Option<&mut Self::BallType>;

    /// Get all balls
    fn get_all_balls(&self) -> Vec<&Self::BallType>;

    /// Get all balls as mutable references
    fn get_all_balls_mut(&mut self) -> Vec<&mut Self::BallType>;

    /// Get the number of balls
    fn ball_count(&self) -> usize;

    /// Initialize balls for a new game
    fn init_balls(&mut self, border: &Border);

    /// Step the manager (update all balls)
    fn step(&mut self, border: &Border, frame_count: usize);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balls::{BallType, FoodBall};

    #[test]
    fn test_manager_base_add_remove() {
        let mut manager: ManagerBase<FoodBall> = ManagerBase::default();
        assert_eq!(manager.ball_count(), 0);

        let ball = FoodBall::new(50.0, 50.0, 100.0);
        let ball_id = ball.ball_id();
        manager.add_ball(ball);
        assert_eq!(manager.ball_count(), 1);
        assert!(manager.get_ball(ball_id).is_some());

        manager.remove_ball(ball_id);
        assert_eq!(manager.ball_count(), 0);
    }

    #[test]
    fn test_manager_base_get_all() {
        let mut manager: ManagerBase<FoodBall> = ManagerBase::default();

        manager.add_ball(FoodBall::new(10.0, 10.0, 100.0));
        manager.add_ball(FoodBall::new(20.0, 20.0, 100.0));
        manager.add_ball(FoodBall::new(30.0, 30.0, 100.0));

        assert_eq!(manager.get_all_balls().len(), 3);
        assert_eq!(manager.get_all_balls_mut().len(), 3);
    }
}
