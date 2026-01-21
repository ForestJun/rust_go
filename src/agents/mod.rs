//! # Agent system
//!
//! Agent implementations for playing Game.

pub mod base;
pub mod bot;

pub use base::{Agent, RandomAgent};
pub use bot::{BotAgent, BotLevel};
