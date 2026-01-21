//! # Food manager implementation

use super::{Manager, ManagerBase};
use crate::balls::FoodBall;
use crate::core::{BallManagerConfig, Border};
use rand::Rng;
use uuid::Uuid;

/// Manager for food balls
#[derive(Debug, Clone)]
pub struct FoodManager {
    /// Base manager functionality
    base: ManagerBase<FoodBall>,

    /// Configuration
    config: BallManagerConfig,

    /// Last refresh frame
    last_refresh: usize,
}

impl FoodManager {
    /// Create a new food manager
    pub fn new(config: &BallManagerConfig, border: &Border) -> Self {
        let mut manager = Self {
            base: ManagerBase::default(),
            config: config.clone(),
            last_refresh: 0,
        };
        manager.init_balls(border);
        manager
    }

    /// Refresh food balls (add more if below minimum)
    pub fn refresh(&mut self, border: &Border, frame_count: usize) {
        if frame_count < self.last_refresh {
            self.last_refresh = 0;
        }

        if frame_count - self.last_refresh < self.config.refresh_frame_freq {
            return;
        }

        let current_count = self.ball_count();
        if current_count < self.config.num_min {
            let needed = (self.config.num_max - current_count).min(
                ((self.config.num_max - current_count) as f32 * self.config.refresh_percent).ceil()
                    as usize,
            );
            for _ in 0..needed {
                let (x, y) = Self::generate_gaussian_pos(border);
                let score = rand::rng().random_range(
                    self.config.ball_settings.score_min..=self.config.ball_settings.score_max,
                );
                let ball = FoodBall::new(x, y, score);
                self.add_ball(ball);
            }
        }

        self.last_refresh = frame_count;
    }

    /// Remove food balls that have been eaten
    pub fn remove_balls(&mut self, ball_ids: &[Uuid]) {
        for &ball_id in ball_ids {
            self.remove_ball(ball_id);
        }
    }

    /// Generate a position using a truncated weighted normal distribution
    /// Probability at center is 3x higher than at edges
    fn generate_gaussian_pos(border: &Border) -> (f32, f32) {
        let mut rng = rand::rng();
        let w = border.width();
        let h = border.height();
        let cx = border.minx + w / 2.0;
        let cy = border.miny + h / 2.0;

        // sigma = half_width / sqrt(2 * ln(3))
        // 2 * ln(3) approx 2.197
        // sqrt(2.197) approx 1.482
        let sigma_x = (w / 2.0) / 1.482;
        let sigma_y = (h / 2.0) / 1.482;

        loop {
            // Box-Muller transform
            let u1: f32 = rng.random_range(0.0..1.0);
            let u2: f32 = rng.random_range(0.0..1.0);

            if u1 <= f32::EPSILON {
                continue;
            }

            let r = (-2.0 * u1.ln()).sqrt();
            let theta = 2.0 * std::f32::consts::PI * u2;

            let z0 = r * theta.cos();
            let z1 = r * theta.sin();

            let x = cx + z0 * sigma_x;
            let y = cy + z1 * sigma_y;

            // Clamp check (rejection sampling)
            if x >= border.minx && x <= border.maxx && y >= border.miny && y <= border.maxy {
                return (x, y);
            }
        }
    }
}

impl Manager for FoodManager {
    type BallType = FoodBall;

    fn add_ball(&mut self, ball: FoodBall) {
        self.base.add_ball(ball);
    }

    fn remove_ball(&mut self, ball_id: Uuid) -> Option<FoodBall> {
        self.base.remove_ball(ball_id)
    }

    fn get_ball(&self, ball_id: Uuid) -> Option<&FoodBall> {
        self.base.get_ball(ball_id)
    }

    fn get_ball_mut(&mut self, ball_id: Uuid) -> Option<&mut FoodBall> {
        self.base.get_ball_mut(ball_id)
    }

    fn get_all_balls(&self) -> Vec<&FoodBall> {
        self.base.get_all_balls()
    }

    fn get_all_balls_mut(&mut self) -> Vec<&mut FoodBall> {
        self.base.get_all_balls_mut()
    }

    fn ball_count(&self) -> usize {
        self.base.ball_count()
    }

    fn init_balls(&mut self, border: &Border) {
        self.base.clear();
        for _ in 0..self.config.num_init {
            let (x, y) = Self::generate_gaussian_pos(border);
            let score = rand::rng().random_range(
                self.config.ball_settings.score_min..=self.config.ball_settings.score_max,
            );
            let ball = FoodBall::new(x, y, score);
            self.add_ball(ball);
        }
    }

    fn step(&mut self, border: &Border, frame_count: usize) {
        // Food balls don't move, just refresh
        self.refresh(border, frame_count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_food_manager_init() {
        let config = BallManagerConfig::default_food();
        let border = Border::new(100.0, 100.0);
        let manager = FoodManager::new(&config, &border);

        assert_eq!(manager.ball_count(), config.num_init);
    }

    #[test]
    fn test_food_manager_refresh() {
        use crate::balls::Ball;
        let config = BallManagerConfig::default_food();
        let border = Border::new(100.0, 100.0);
        let mut manager = FoodManager::new(&config, &border);

        // Remove some balls
        let ball_ids: Vec<_> = manager
            .get_all_balls()
            .into_iter()
            .take(5)
            .map(|b| b.ball_id())
            .collect();
        manager.remove_balls(&ball_ids);

        // Default config has 800 initial balls, removed 5, so 795 remaining
        assert_eq!(manager.ball_count(), 795);

        // Step to refresh
        manager.step(&border, 1);

        // Should have added more food
        assert!(manager.ball_count() > 5);
    }

    #[test]
    fn test_food_manager_remove() {
        use crate::balls::Ball;
        let config = BallManagerConfig::default_food();
        let border = Border::new(100.0, 100.0);
        let mut manager = FoodManager::new(&config, &border);

        let ball = manager.get_all_balls()[0];
        let ball_id = ball.ball_id();

        assert!(manager.get_ball(ball_id).is_some());
        manager.remove_ball(ball_id);
        assert!(manager.get_ball(ball_id).is_none());
    }
}
