//! # Thorns manager implementation

use super::{Manager, ManagerBase};
use crate::balls::{Ball, ThornsBall};
use crate::core::{BallManagerConfig, Border};
use rand::Rng;
use uuid::Uuid;

/// Manager for thorns balls
#[derive(Debug, Clone)]
pub struct ThornsManager {
    base: ManagerBase<ThornsBall>,
    config: BallManagerConfig,
    last_refresh: usize,
}

impl ThornsManager {
    pub fn new(config: &BallManagerConfig, border: &Border) -> Self {
        let mut manager = Self {
            base: ManagerBase::default(),
            config: config.clone(),
            last_refresh: 0,
        };
        manager.init_balls(border);
        manager
    }

    pub fn refresh(&mut self, border: &Border, frame_count: usize) {
        if frame_count.saturating_sub(self.last_refresh) < self.config.refresh_frame_freq {
            return;
        }

        let current_count = self.ball_count();
        if current_count < self.config.num_max {
            let needed = (self.config.num_max - current_count).min(
                ((self.config.num_max - current_count) as f32 * self.config.refresh_percent).ceil()
                    as usize,
            );
            for _ in 0..needed {
                let (x, y) = Self::generate_edge_biased_pos(border);
                let score = rand::rng().random_range(
                    self.config.ball_settings.score_min..=self.config.ball_settings.score_max,
                );
                let ball = ThornsBall::new(x, y, score);
                self.add_ball(ball);
            }
        }

        self.last_refresh = frame_count;
    }

    /// Generate a position biased towards edges (opposite of food distribution)
    /// Probability at edges is 3x higher than at center
    fn generate_edge_biased_pos(border: &Border) -> (f32, f32) {
        let mut rng = rand::rng();
        let w = border.width();
        let h = border.height();
        let cx = border.minx + w / 2.0;
        let cy = border.miny + h / 2.0;

        // Same sigma as food, but we'll invert the distance from center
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

            // Generate position centered, then reflect away from center
            let temp_x = cx + z0 * sigma_x;
            let temp_y = cy + z1 * sigma_y;

            // Reflect: if closer to center, push to opposite edge
            let x = cx + (cx - temp_x);
            let y = cy + (cy - temp_y);

            // Clamp check
            if x >= border.minx && x <= border.maxx && y >= border.miny && y <= border.maxy {
                return (x, y);
            }
        }
    }
}

impl Manager for ThornsManager {
    type BallType = ThornsBall;

    fn add_ball(&mut self, ball: ThornsBall) {
        self.base.add_ball(ball);
    }

    fn remove_ball(&mut self, ball_id: Uuid) -> Option<ThornsBall> {
        self.base.remove_ball(ball_id)
    }

    fn get_ball(&self, ball_id: Uuid) -> Option<&ThornsBall> {
        self.base.get_ball(ball_id)
    }

    fn get_ball_mut(&mut self, ball_id: Uuid) -> Option<&mut ThornsBall> {
        self.base.get_ball_mut(ball_id)
    }

    fn get_all_balls(&self) -> Vec<&ThornsBall> {
        self.base.get_all_balls()
    }

    fn get_all_balls_mut(&mut self) -> Vec<&mut ThornsBall> {
        self.base.get_all_balls_mut()
    }

    fn ball_count(&self) -> usize {
        self.base.ball_count()
    }

    fn init_balls(&mut self, border: &Border) {
        self.base.clear();
        for _ in 0..self.config.num_init {
            let (x, y) = Self::generate_edge_biased_pos(border);
            let score = rand::rng().random_range(
                self.config.ball_settings.score_min..=self.config.ball_settings.score_max,
            );
            let ball = ThornsBall::new(x, y, score);
            self.add_ball(ball);
        }
        self.last_refresh = 0;
    }

    fn step(&mut self, border: &Border, frame_count: usize) {
        // Update all thorns (for pushed thorns)
        for thorns in self.get_all_balls_mut() {
            thorns.step(border);
        }

        // Refresh if needed
        self.refresh(border, frame_count);
    }
}
