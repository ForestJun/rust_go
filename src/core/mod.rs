//! # Core module
//!
//! Contains the game server, configuration, and core data structures.

pub mod config;
pub mod border;
pub mod server;
pub mod spatial_hash;

pub use config::{ServerConfig, CollisionDetectionConfig, CollisionDetectionType, ManagerSettings, ObservationSettings, BallManagerConfig, PlayerManagerConfig};
pub use border::Border;
pub use server::{Server, Action};

use uuid::Uuid;

/// Player identifier
pub type PlayerId = Uuid;

/// Team identifier
pub type TeamId = usize;

/// Ball identifier
pub type BallId = Uuid;
