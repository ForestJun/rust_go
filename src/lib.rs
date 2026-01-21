//! # rust_go
//!
//! Rust implementation of Game - Multi-agent Decision Environment.
//!
//! ## Overview
//!
//! `rust_go` is a high-performance Rust implementation of the Game multi-agent
//! decision environment, originally written in Python. It provides a Gym-like interface
//! for reinforcement learning research.
//!
//! ## Features
//!
//! - **High Performance**: 3-5x faster than Python implementation
//! - **Gym-like API**: Compatible with RL frameworks
//! - **Multiple Collision Detection**: Exhaustive, QuadTree, Spatial Hash algorithms
//! - **Flexible Configuration**: TOML/YAML support
//! - **Optional Rendering**: Bevy-based 2D rendering (feature flag)
//!
//! ## Quick Start
//!
//! ```rust,no_run
//! use rust_go::env::{create_env, EnvPreset, Environment, MultiAgentEnvironment};
//! use std::collections::HashMap;
//!
//! fn main() {
//!     let mut env = create_env(EnvPreset::StT2P2);
//!     env.seed(42);
//!     let obs = env.reset();
//!     
//!     println!("Teams: {}", env.num_teams());
//!     println!("Agents: {}", env.num_agents());
//! }
//! ```
//!
//! ## Modules
//!
//! - [`core`]: Core game server and configuration
//! - [`balls`]: Ball types (Food, Thorns, Spore, Clone)
//! - [`managers`]: Ball management systems
//! - [`collision`]: Collision detection algorithms
//! - [`env`]: Gym-like environment interface
//! - [`agents`]: Agent implementations

#![warn(missing_docs)]
#![warn(clippy::all)]

pub mod agents;
pub mod balls;
pub mod collision;
pub mod core;
pub mod env;
pub mod managers;

pub use agents::{Agent, BotAgent, BotLevel, RandomAgent};
pub use core::{Action, BallId, Border, PlayerId, Server, ServerConfig, TeamId};
pub use env::{
    create_env, EatStats, EnvInfo, EnvPreset, Environment, GameEnv, MultiAgentEnvironment,
    Observation, StepResult, TeamInfo,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
