//! # Manager system
//!
//! Manages different types of balls in the game.

pub mod base;
pub mod food;
pub mod thorns;
pub mod spore;
pub mod player;

pub use base::{Manager, ManagerBase};
pub use food::FoodManager;
pub use thorns::ThornsManager;
pub use spore::SporeManager;
pub use player::PlayerManager;

use crate::core::Border;

/// Generic manager state holder
#[derive(Debug, Clone)]
pub struct Managers {
    pub food: FoodManager,
    pub thorns: ThornsManager,
    pub spore: SporeManager,
    pub player: PlayerManager,
}

impl Managers {
    pub fn new(config: &crate::core::ManagerSettings, border: &Border) -> Self {
        Self {
            food: FoodManager::new(&config.food_manager, border),
            thorns: ThornsManager::new(&config.thorns_manager, border),
            spore: SporeManager::new(&config.spore_manager),
            player: PlayerManager::new(&config.player_manager),
        }
    }

    pub fn step_all(&mut self, border: &Border, frame_count: usize) {
        self.food.step(border, frame_count);
        self.thorns.step(border, frame_count);
        self.spore.step(border, frame_count);
        self.player.step(border, frame_count);
    }
}
