//! # Game environment implementation
//!
//! Implements the Environment trait for Game with full Gym-compatible interface.

use crate::balls::Ball;
use crate::core::{Action, Server, ServerConfig};
use crate::env::{
    observation::{BallObservation, CloneObservation, VelocityObservation},
    EatStats, EnvInfo, Environment, GlobalState, MultiAgentEnvironment, Observation,
    OverlapObservation, PlayerId, PlayerObservation, Space, StepResult, TeamId, TeamInfo,
    ViewRectangle,
};
use crate::managers::Manager;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvPreset {
    StT1P1,
    StT1P2,
    StT2P1,
    StT2P2,
    StT3P2,
    StT4P3,
    StT5P3,
    StT6P4,
    Custom,
}

impl EnvPreset {
    pub fn to_config(&self) -> ServerConfig {
        match self {
            EnvPreset::StT1P1 => Self::st_t1p1(),
            EnvPreset::StT1P2 => Self::st_t1p2(),
            EnvPreset::StT2P1 => Self::st_t2p1(),
            EnvPreset::StT2P2 => Self::st_t2p2(),
            EnvPreset::StT3P2 => Self::st_t3p2(),
            EnvPreset::StT4P3 => Self::st_t4p3(),
            EnvPreset::StT5P3 => Self::st_t5p3(),
            EnvPreset::StT6P4 => Self::st_t6p4(),
            EnvPreset::Custom => ServerConfig::default(),
        }
    }

    fn st_t1p1() -> ServerConfig {
        ServerConfig {
            team_num: 1,
            player_num_per_team: 1,
            map_width: 64.0,
            map_height: 64.0,
            frame_limit: 60 * 3 * 20,
            ..Default::default()
        }
    }

    fn st_t1p2() -> ServerConfig {
        ServerConfig {
            team_num: 1,
            player_num_per_team: 2,
            map_width: 64.0,
            map_height: 64.0,
            frame_limit: 60 * 3 * 20,
            ..Default::default()
        }
    }

    fn st_t2p1() -> ServerConfig {
        ServerConfig {
            team_num: 2,
            player_num_per_team: 1,
            map_width: 64.0,
            map_height: 64.0,
            frame_limit: 60 * 3 * 20,
            ..Default::default()
        }
    }

    fn st_t2p2() -> ServerConfig {
        ServerConfig {
            team_num: 2,
            player_num_per_team: 2,
            map_width: 64.0,
            map_height: 64.0,
            frame_limit: 60 * 3 * 20,
            ..Default::default()
        }
    }

    fn st_t3p2() -> ServerConfig {
        ServerConfig {
            team_num: 3,
            player_num_per_team: 2,
            map_width: 128.0,
            map_height: 128.0,
            frame_limit: 60 * 5 * 20,
            ..Default::default()
        }
    }

    fn st_t4p3() -> ServerConfig {
        ServerConfig {
            team_num: 4,
            player_num_per_team: 3,
            map_width: 256.0,
            map_height: 256.0,
            frame_limit: 60 * 10 * 20,
            ..Default::default()
        }
    }

    fn st_t5p3() -> ServerConfig {
        ServerConfig {
            team_num: 5,
            player_num_per_team: 3,
            map_width: 384.0,
            map_height: 384.0,
            frame_limit: 60 * 15 * 20,
            ..Default::default()
        }
    }

    fn st_t6p4() -> ServerConfig {
        ServerConfig {
            team_num: 6,
            player_num_per_team: 4,
            map_width: 512.0,
            map_height: 512.0,
            frame_limit: 60 * 20 * 20,
            ..Default::default()
        }
    }
}

pub fn create_env(preset: EnvPreset) -> GameEnv {
    GameEnv::new(preset.to_config())
}

pub fn create_env_with_config(config: ServerConfig) -> GameEnv {
    GameEnv::new(config)
}

pub struct GameEnv {
    pub server: Server,
    config: ServerConfig,
    step_mul: usize,
    last_scores: HashMap<PlayerId, f32>,
    last_player_rewards: HashMap<PlayerId, f32>,
    info: EnvInfo,
    action_space: Space,
    observation_space: Space,
    rng_seed: Option<u64>,
}

impl GameEnv {
    pub fn new(config: ServerConfig) -> Self {
        let server = Server::new(config.clone());
        let action_space = Space::box_3d(-1.0, 1.0);
        let observation_space = Space::discrete(1);

        let mut env = Self {
            server,
            config,
            step_mul: 2,
            last_scores: HashMap::new(),
            last_player_rewards: HashMap::new(),
            info: EnvInfo::new(),
            action_space,
            observation_space,
            rng_seed: None,
        };
        env.reset();
        env
    }

    pub fn with_step_mul(mut self, step_mul: usize) -> Self {
        self.step_mul = step_mul.max(1);
        self
    }

    pub fn default_config() -> Self {
        Self::new(ServerConfig::default())
    }

    fn generate_observation(&self) -> Observation {
        let border = self.server.border();
        let global = GlobalState {
            leaderboard: self.server.get_team_scores(),
            border: [border.minx, border.miny, border.maxx, border.maxy],
            frame_count: self.server.frame_count(),
            remaining_frames: self
                .config
                .frame_limit
                .saturating_sub(self.server.frame_count()),
        };

        let mut obs = Observation::new(global);

        for player_info in self.server.managers.player.get_all_player_info() {
            let player_obs = self.generate_player_observation(player_info.player_id);
            obs.add_player_obs(player_info.player_id, player_obs);
        }

        obs
    }

    fn generate_player_observation(&self, player_id: PlayerId) -> PlayerObservation {
        let clones: Vec<_> = self
            .server
            .managers
            .player
            .get_all_balls()
            .into_iter()
            .filter(|c| c.player_id == player_id)
            .collect();

        let rectangle = if clones.is_empty() {
            ViewRectangle::new(0.0, 0.0, 10.0, 10.0)
        } else {
            self.calculate_view_rectangle(&clones)
        };

        let overlap = self.get_overlap(&rectangle, player_id);

        let player_info = self
            .server
            .managers
            .player
            .get_player_info(player_id)
            .unwrap_or_else(|| &self.server.managers.player.get_all_player_info()[0]);

        let can_split = clones.iter().any(|c| c.can_split);
        let can_eject = clones.iter().any(|c| c.can_eject);

        PlayerObservation {
            rectangle,
            overlap,
            team_id: player_info.team_id,
            score: player_info.score,
            can_eject,
            can_split,
        }
    }

    fn calculate_view_rectangle(&self, clones: &[&crate::balls::CloneBall]) -> ViewRectangle {
        let vision_scale = self.config.obs_settings.partial.scale_up_ratio;

        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;

        for clone in clones {
            let pos = clone.position();
            let r = clone.radius() * vision_scale;
            min_x = min_x.min(pos.x - r);
            min_y = min_y.min(pos.y - r);
            max_x = max_x.max(pos.x + r);
            max_y = max_y.max(pos.y + r);
        }

        let min_vision = self.config.obs_settings.partial.vision_x_min;
        if max_x - min_x < min_vision {
            let center = (min_x + max_x) / 2.0;
            min_x = center - min_vision / 2.0;
            max_x = center + min_vision / 2.0;
        }

        let min_vision_y = self.config.obs_settings.partial.vision_y_min;
        if max_y - min_y < min_vision_y {
            let center = (min_y + max_y) / 2.0;
            min_y = center - min_vision_y / 2.0;
            max_y = center + min_vision_y / 2.0;
        }

        ViewRectangle::new(min_x, min_y, max_x, max_y)
    }

    fn get_overlap(&self, rectangle: &ViewRectangle, _player_id: PlayerId) -> OverlapObservation {
        let mut overlap = OverlapObservation::new();

        for food in self.server.managers.food.get_all_balls() {
            let pos: nalgebra::Vector2<f32> = food.position();
            if rectangle.contains(pos.x, pos.y) {
                overlap.food.push(BallObservation {
                    position: [pos.x, pos.y],
                    radius: food.radius(),
                    score: food.score(),
                });
            }
        }

        for thorns in self.server.managers.thorns.get_all_balls() {
            let pos: nalgebra::Vector2<f32> = thorns.position();
            if rectangle.contains(pos.x, pos.y) {
                overlap.thorns.push(VelocityObservation {
                    position: [pos.x, pos.y],
                    radius: thorns.radius(),
                    score: thorns.score(),
                    velocity: [thorns.velocity().x, thorns.velocity().y],
                });
            }
        }

        for spore in self.server.managers.spore.get_all_balls() {
            let pos: nalgebra::Vector2<f32> = spore.position();
            if rectangle.contains(pos.x, pos.y) {
                overlap.spore.push(VelocityObservation {
                    position: [pos.x, pos.y],
                    radius: spore.radius(),
                    score: spore.score(),
                    velocity: [spore.velocity().x, spore.velocity().y],
                });
            }
        }

        for clone in self.server.managers.player.get_all_balls() {
            let pos: nalgebra::Vector2<f32> = clone.position();
            if rectangle.contains(pos.x, pos.y) {
                overlap.clone.push(CloneObservation {
                    position: [pos.x, pos.y],
                    radius: clone.radius(),
                    score: clone.score(),
                    velocity: [clone.velocity().x, clone.velocity().y],
                    direction: [clone.action_direction.x, clone.action_direction.y],
                    player_id: clone.player_id,
                    team_id: clone.team_id,
                });
            }
        }

        overlap
    }

    fn calculate_player_rewards(&mut self) -> HashMap<PlayerId, f32> {
        let mut rewards = HashMap::new();
        for player_info in self.server.managers.player.get_all_player_info() {
            let last_score = self
                .last_scores
                .get(&player_info.player_id)
                .copied()
                .unwrap_or(0.0);
            let reward = player_info.score - last_score;
            rewards.insert(player_info.player_id, reward);
            self.last_scores
                .insert(player_info.player_id, player_info.score);
        }
        self.last_player_rewards = rewards.clone();
        rewards
    }

    fn calculate_total_reward(&mut self) -> f32 {
        let rewards = self.calculate_player_rewards();
        rewards.values().sum()
    }

    fn build_eat_stats(&self) -> HashMap<PlayerId, EatStats> {
        let mut stats = HashMap::new();
        for player_info in self.server.managers.player.get_all_player_info() {
            stats.insert(player_info.player_id, EatStats::default());
        }
        stats
    }
}

impl Environment for GameEnv {
    type Action = Action;
    type Observation = Observation;
    type Reward = f32;

    fn step(
        &mut self,
        actions: &HashMap<PlayerId, Action>,
    ) -> StepResult<Self::Observation, Self::Reward> {
        let server_actions: HashMap<uuid::Uuid, Action> =
            actions.iter().map(|(k, v)| (*k, *v)).collect();

        for i in 0..self.step_mul {
            if i == 0 {
                self.server.step_one_frame(server_actions.clone());
            } else {
                self.server.step_one_frame(HashMap::new());
            }
        }

        let observation = self.generate_observation();
        let reward = self.calculate_total_reward();

        let done = self.server.is_game_over();
        let truncated = done && self.server.frame_count() >= self.config.frame_limit;

        self.info = EnvInfo {
            data: {
                let mut data = HashMap::new();
                data.insert(
                    "frame_count".to_string(),
                    self.server.frame_count().to_string(),
                );
                data
            },
            eats: self.build_eat_stats(),
        };

        StepResult {
            observation,
            reward,
            done,
            truncated,
            info: self.info.clone(),
        }
    }

    fn reset(&mut self) -> Self::Observation {
        if let Some(seed) = self.rng_seed {
            self.server = Server::new_with_seed(self.config.clone(), seed);
        } else {
            self.server.reset();
        }
        self.last_scores.clear();
        self.last_player_rewards.clear();

        for player_info in self.server.managers.player.get_all_player_info() {
            self.last_scores
                .insert(player_info.player_id, player_info.score);
        }

        self.generate_observation()
    }

    fn close(&mut self) {}

    fn action_space(&self) -> &Space {
        &self.action_space
    }

    fn observation_space(&self) -> &Space {
        &self.observation_space
    }

    fn info(&self) -> EnvInfo {
        self.info.clone()
    }

    fn seed(&mut self, seed: u64) {
        self.rng_seed = Some(seed);
    }
}

impl MultiAgentEnvironment for GameEnv {
    fn num_agents(&self) -> usize {
        self.server.managers.player.get_all_player_info().len()
    }

    fn agent_ids(&self) -> Vec<uuid::Uuid> {
        self.server
            .managers
            .player
            .get_all_player_info()
            .iter()
            .map(|p| p.player_id)
            .collect()
    }

    fn num_teams(&self) -> usize {
        self.config.team_num
    }

    fn team_ids(&self) -> Vec<TeamId> {
        (0..self.config.team_num).collect()
    }

    fn get_team_info(&self, team_id: TeamId) -> Option<TeamInfo> {
        if team_id >= self.config.team_num {
            return None;
        }

        let player_ids: Vec<PlayerId> = self
            .server
            .managers
            .player
            .get_all_player_info()
            .iter()
            .filter(|p| p.team_id == team_id)
            .map(|p| p.player_id)
            .collect();

        let score = self
            .server
            .get_team_scores()
            .get(&team_id)
            .copied()
            .unwrap_or(0.0);

        Some(TeamInfo {
            team_id,
            player_ids,
            score,
        })
    }

    fn get_team_infos(&self) -> Vec<TeamInfo> {
        (0..self.config.team_num)
            .filter_map(|tid| self.get_team_info(tid))
            .collect()
    }

    fn get_player_rewards(&self) -> HashMap<PlayerId, f32> {
        self.last_player_rewards.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_env_creation() {
        let env = GameEnv::default_config();
        assert!(!env.server.is_game_over());
    }

    #[test]
    fn test_env_reset() {
        let mut env = GameEnv::default_config();
        let obs = env.reset();
        assert!(!obs.players.is_empty());
    }

    #[test]
    fn test_env_step() {
        let mut env = GameEnv::default_config();
        env.reset();

        let mut actions = HashMap::new();
        if let Some(player_info) = env.server.managers.player.get_all_player_info().first() {
            actions.insert(player_info.player_id, Action::move_only(0.5, 0.5));
        }

        let result = env.step(&actions);
        assert!(!result.done);
    }

    #[test]
    fn test_create_env() {
        let env = create_env(EnvPreset::StT2P2);
        assert_eq!(env.num_teams(), 2);
        assert_eq!(env.num_agents(), 4);
    }

    #[test]
    fn test_step_mul() {
        let env = GameEnv::default_config().with_step_mul(4);
        assert_eq!(env.step_mul, 4);
    }

    #[test]
    fn test_seed() {
        let mut env = create_env(EnvPreset::StT1P1);
        env.seed(42);
        let obs1 = env.reset();

        let mut env2 = create_env(EnvPreset::StT1P1);
        env2.seed(42);
        let obs2 = env2.reset();

        assert_eq!(obs1.global.leaderboard, obs2.global.leaderboard);
    }

    #[test]
    fn test_multi_agent_interface() {
        let env = create_env(EnvPreset::StT2P2);

        assert_eq!(env.num_teams(), 2);
        assert_eq!(env.team_ids(), vec![0, 1]);

        let team_infos = env.get_team_infos();
        assert_eq!(team_infos.len(), 2);

        for team_info in &team_infos {
            assert_eq!(team_info.player_ids.len(), 2);
        }
    }
}
