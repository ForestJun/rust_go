//! # Environment trait
//!
//! Gym-like environment interface for reinforcement learning.

use crate::env::Space;
use std::collections::HashMap;

pub type PlayerId = uuid::Uuid;
pub type TeamId = usize;

#[derive(Debug, Clone, Default)]
pub struct EnvInfo {
    pub data: HashMap<String, String>,
    pub eats: HashMap<PlayerId, EatStats>,
}

#[derive(Debug, Clone, Default)]
pub struct EatStats {
    pub food: usize,
    pub thorns: usize,
    pub spore: usize,
    pub clone_self: usize,
    pub clone_team: usize,
    pub clone_other: usize,
    pub eaten: usize,
}

impl EnvInfo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.data.insert(key.into(), value.into());
    }
}

#[derive(Debug, Clone)]
pub struct StepResult<Obs, Reward> {
    pub observation: Obs,
    pub reward: Reward,
    pub done: bool,
    pub truncated: bool,
    pub info: EnvInfo,
}

pub trait Environment {
    type Action: Clone;
    type Observation: Clone;
    type Reward: Clone;

    fn step(
        &mut self,
        actions: &HashMap<uuid::Uuid, Self::Action>,
    ) -> StepResult<Self::Observation, Self::Reward>;
    fn reset(&mut self) -> Self::Observation;
    fn close(&mut self);
    fn action_space(&self) -> &Space;
    fn observation_space(&self) -> &Space;
    fn info(&self) -> EnvInfo;
    fn seed(&mut self, seed: u64);
}

#[derive(Debug, Clone)]
pub struct TeamInfo {
    pub team_id: TeamId,
    pub player_ids: Vec<PlayerId>,
    pub score: f32,
}

pub trait MultiAgentEnvironment: Environment {
    fn num_agents(&self) -> usize;
    fn agent_ids(&self) -> Vec<uuid::Uuid>;
    fn num_teams(&self) -> usize;
    fn team_ids(&self) -> Vec<TeamId>;
    fn get_team_info(&self, team_id: TeamId) -> Option<TeamInfo>;
    fn get_team_infos(&self) -> Vec<TeamInfo>;
    fn get_player_rewards(&self) -> HashMap<PlayerId, f32>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_env_info() {
        let mut info = EnvInfo::new();
        info.insert("key", "value");
        assert_eq!(info.data.get("key"), Some(&"value".to_string()));
    }

    #[test]
    fn test_step_result() {
        let result = StepResult::<(), f32> {
            observation: (),
            reward: 1.0,
            done: false,
            truncated: false,
            info: EnvInfo::new(),
        };
        assert_eq!(result.reward, 1.0);
        assert!(!result.done);
    }
}
