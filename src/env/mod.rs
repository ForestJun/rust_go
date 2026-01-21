//! # Environment interface
//!
//! Gym-like environment interface for reinforcement learning.

pub mod game;
pub mod observation;
pub mod space;
pub mod r#trait;

pub use game::{create_env, EnvPreset, GameEnv};
pub use observation::{
    GlobalState, Observation, OverlapObservation, PlayerObservation, ViewRectangle,
};
pub use r#trait::{
    EatStats, EnvInfo, Environment, MultiAgentEnvironment, PlayerId, StepResult, TeamId, TeamInfo,
};
pub use space::{Box, Discrete, Space, SpaceType};
