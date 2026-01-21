//! # Spore manager implementation

use super::{Manager, ManagerBase};
use crate::balls::{Ball, SporeBall};
use crate::core::Border;
use uuid::Uuid;

/// Manager for spore balls
#[derive(Debug, Clone)]
pub struct SporeManager {
    base: ManagerBase<SporeBall>,
    max_spores: usize,
}

impl SporeManager {
    pub fn new(config: &crate::core::BallManagerConfig) -> Self {
        Self {
            base: ManagerBase::default(),
            max_spores: config.num_max,
        }
    }

    /// Refresh spores (no-op, spores are only created by players)
    pub fn refresh(&mut self, _border: &Border, _frame_count: usize) {
        // Spores are not auto-generated, only ejected by players
    }

    /// Remove expired spores
    fn cleanup_expired(&mut self) {
        let expired_ids: Vec<Uuid> = self
            .get_all_balls()
            .into_iter()
            .filter(|s| s.is_expired())
            .map(|s| s.ball_id())
            .collect();
        for id in expired_ids {
            self.remove_ball(id);
        }
    }

    /// Get max spores limit
    pub fn max_spores(&self) -> usize {
        self.max_spores
    }
}

impl Manager for SporeManager {
    type BallType = SporeBall;

    fn add_ball(&mut self, ball: SporeBall) {
        if self.ball_count() < self.max_spores {
            self.base.add_ball(ball);
        }
    }

    fn remove_ball(&mut self, ball_id: Uuid) -> Option<SporeBall> {
        self.base.remove_ball(ball_id)
    }

    fn get_ball(&self, ball_id: Uuid) -> Option<&SporeBall> {
        self.base.get_ball(ball_id)
    }

    fn get_ball_mut(&mut self, ball_id: Uuid) -> Option<&mut SporeBall> {
        self.base.get_ball_mut(ball_id)
    }

    fn get_all_balls(&self) -> Vec<&SporeBall> {
        self.base.get_all_balls()
    }

    fn get_all_balls_mut(&mut self) -> Vec<&mut SporeBall> {
        self.base.get_all_balls_mut()
    }

    fn ball_count(&self) -> usize {
        self.base.ball_count()
    }

    fn init_balls(&mut self, _border: &Border) {
        // Spores are not initialized, only ejected by players
    }

    fn step(&mut self, border: &Border, _frame_count: usize) {
        // Update all spores
        for spore in self.get_all_balls_mut() {
            spore.step(border);
        }

        // Remove expired spores
        self.cleanup_expired();
    }
}
