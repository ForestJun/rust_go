//! # Player manager implementation

use super::{Manager, ManagerBase};
use crate::balls::{Ball, CloneBall, Vec2};
use crate::core::{Border, PlayerId, PlayerManagerConfig, TeamId};
use std::collections::HashMap;
use uuid::Uuid;

/// Player information
#[derive(Debug, Clone)]
pub struct PlayerInfo {
    pub player_id: PlayerId,
    pub team_id: TeamId,
    pub score: f32,
    pub clone_count: usize,
}

/// Manager for player clone balls
#[derive(Debug, Clone)]
pub struct PlayerManager {
    base: ManagerBase<CloneBall>,
    config: PlayerManagerConfig,
    player_info: HashMap<PlayerId, PlayerInfo>,
}

impl PlayerManager {
    pub fn new(config: &PlayerManagerConfig) -> Self {
        Self {
            base: ManagerBase::default(),
            config: config.clone(),
            player_info: HashMap::new(),
        }
    }

    /// Initialize players for a new game
    pub fn init_players(&mut self, team_num: usize, players_per_team: usize, border: &Border) {
        self.base.clear();
        self.player_info.clear();

        let use_spawn_points = team_num == 4;
        let spawn_points = if use_spawn_points {
            Some(vec![
                (border.width() * 0.25, border.height() * 0.25),
                (border.width() * 0.75, border.height() * 0.25),
                (border.width() * 0.25, border.height() * 0.75),
                (border.width() * 0.75, border.height() * 0.75),
            ])
        } else {
            None
        };

        for team_id in 0..team_num {
            for player_idx in 0..players_per_team {
                let player_id = Uuid::new_v4();

                // Calculate spawn position
                let (x, y) = if let Some(ref points) = spawn_points {
                    let base = points[team_id % points.len()];
                    let offset_x = (player_idx as f32 * 5.0) - 10.0;
                    let offset_y = (player_idx as f32 * 5.0) - 10.0;
                    (base.0 + offset_x, base.1 + offset_y)
                } else {
                    use rand::Rng;
                    let mut rng = rand::rng();
                    (
                        rng.random_range(10.0..=border.width() - 10.0),
                        rng.random_range(10.0..=border.height() - 10.0),
                    )
                };

                let clone = CloneBall::new(
                    player_id,
                    team_id,
                    x,
                    y,
                    self.config.init_score,
                    self.config.min_split_radius,
                    self.config.min_eject_score,
                );

                self.base.add_ball(clone);
                self.player_info.insert(
                    player_id,
                    PlayerInfo {
                        player_id,
                        team_id,
                        score: self.config.init_score,
                        clone_count: 1,
                    },
                );
            }
        }
    }

    /// Get player info
    pub fn get_player_info(&self, player_id: PlayerId) -> Option<&PlayerInfo> {
        self.player_info.get(&player_id)
    }

    /// Get mutable player info
    pub fn get_player_info_mut(&mut self, player_id: PlayerId) -> Option<&mut PlayerInfo> {
        self.player_info.get_mut(&player_id)
    }

    /// Get mutable player info (alias for get_player_info_mut)
    pub fn get_player_mut(&mut self, player_id: PlayerId) -> Option<&mut PlayerInfo> {
        self.get_player_info_mut(player_id)
    }

    /// Get all player info
    pub fn get_all_player_info(&self) -> Vec<&PlayerInfo> {
        self.player_info.values().collect()
    }

    /// Get team scores
    pub fn get_team_scores(&self) -> HashMap<TeamId, f32> {
        let mut scores = HashMap::new();
        for info in self.player_info.values() {
            *scores.entry(info.team_id).or_insert(0.0) += info.score;
        }
        scores
    }

    /// Add a clone ball for a player
    pub fn add_clone(&mut self, player_id: PlayerId, clone: CloneBall) -> bool {
        if let Some(info) = self.player_info.get_mut(&player_id) {
            if info.clone_count < self.config.max_clone_num {
                self.base.add_ball(clone);
                info.clone_count += 1;
                return true;
            }
        }
        false
    }

    /// Update player scores after eating
    pub fn update_scores(&mut self, player_scores: &HashMap<PlayerId, f32>) {
        for (player_id, delta) in player_scores {
            if let Some(info) = self.player_info.get_mut(player_id) {
                info.score += delta;
            }
        }
    }

    /// Apply decay to all clone balls
    fn apply_decay(&mut self) {
        let decay_rate = self.config.decay_rate;
        for clone in self.get_all_balls_mut() {
            clone.apply_decay(decay_rate);
        }
    }

    /// Remove clone balls that were eaten
    pub fn remove_clones(&mut self, clone_ids: &[Uuid]) {
        for &clone_id in clone_ids {
            if let Some(clone) = self.base.remove_ball(clone_id) {
                if let Some(info) = self.player_info.get_mut(&clone.player_id) {
                    info.clone_count = info.clone_count.saturating_sub(1);
                    info.score -= clone.score();
                }
            }
        }
    }

    /// Get all clone balls (alias for get_all_balls)
    pub fn get_all_clones(&self) -> Vec<&CloneBall> {
        self.get_all_balls()
    }

    /// Get clone by ball_id (alias for get_ball)
    pub fn get_clone(&self, ball_id: Uuid) -> Option<&CloneBall> {
        self.get_ball(ball_id)
    }

    /// Get mutable clone by ball_id (alias for get_ball_mut)
    pub fn get_clone_mut(&mut self, ball_id: Uuid) -> Option<&mut CloneBall> {
        self.get_ball_mut(ball_id)
    }

    /// Remove a single clone ball by id
    pub fn remove_clone(&mut self, ball_id: Uuid) {
        self.remove_clones(&[ball_id]);
    }

    /// Handle player eating thorns (explosive split)
    pub fn eat_thorns(
        &mut self,
        clone_id: Uuid,
        thorns_score: f32,
        max_spores_limit: usize,
    ) -> Option<(f32, Vec2)> {
        // Extract info first to avoid borrow conflicts
        let (player_id, team_id, pos, original_radius, current_clone_score) =
            if let Some(clone) = self.get_clone(clone_id) {
                (
                    clone.player_id,
                    clone.team_id,
                    clone.position(),
                    clone.radius(),
                    clone.score(),
                )
            } else {
                return None;
            };

        let current_count = self
            .player_info
            .get(&player_id)
            .map(|i| i.clone_count)
            .unwrap_or(0);

        // Calculate limits
        let max_clones = self.config.max_clone_num;
        let available_slots = max_clones.saturating_sub(current_count);

        use rand::Rng;
        let mut rng = rand::rng();

        // 1. Random split count: 4 to 8 (capped by available)
        // If available_slots is very small, we just split as much as we can.
        let desired_new = rng.random_range(4..=8);
        let num_new = desired_new.min(available_slots);

        // 2. Random score loss (50% - 90%) - this becomes spores
        let loss_ratio: f32 = rng.random_range(0.5..=0.9);
        let raw_total_score = current_clone_score + thorns_score;

        // Quantize loss to be a multiple of spore score (1400)
        // This ensures no mass evaporates (remainder stays with player)
        const SPORE_SCORE: f32 = 1400.0;
        let p_loss = raw_total_score * loss_ratio;

        // Cap spores by limit
        let num_spores_f32 = (p_loss / SPORE_SCORE).floor();
        let num_spores = num_spores_f32.min(max_spores_limit as f32);

        let lost_score = num_spores * SPORE_SCORE;

        let reduced_total_score = raw_total_score - lost_score;

        // 3. Distribute remaining score randomly among (num_new + 1) balls
        let total_balls = num_new + 1;
        // Generate random weights (e.g., 0.5 to 1.5)
        let weights: Vec<f32> = (0..total_balls)
            .map(|_| rng.random_range(0.5..1.5))
            .collect();
        let sum_weights: f32 = weights.iter().sum();

        // Calculate scores for each ball
        let scores: Vec<f32> = weights
            .iter()
            .map(|w| (w / sum_weights) * reduced_total_score)
            .map(|s| s.min(self.config.on_thorns_part_score_max)) // Cap if needed
            .collect();

        let mut actual_new_total = 0.0;

        // Update original clone (index 0)
        let score_0 = scores[0];
        if let Some(clone) = self.get_clone_mut(clone_id) {
            clone.set_score(score_0);
            actual_new_total += score_0;
        }

        // Spawn new clones (indices 1..total_balls)
        for i in 0..num_new {
            let score = scores[i + 1];
            actual_new_total += score;

            // Random explosion direction
            let angle = rng.random_range(0.0..std::f32::consts::TAU);
            let direction = crate::balls::Vec2::new(angle.cos(), angle.sin());

            let new_radius = crate::balls::score_to_radius(score);
            let offset_dist = original_radius + new_radius;
            let spawn_pos = pos + direction * offset_dist;

            let new_clone =
                CloneBall::from_thorns_split(player_id, team_id, spawn_pos, score, direction);

            self.add_clone(player_id, new_clone);
        }

        // Update player total score
        if let Some(info) = self.player_info.get_mut(&player_id) {
            // Delta = New Total Mass - Old Clone Mass
            let delta = actual_new_total - current_clone_score;
            info.score += delta;
        }

        Some((lost_score, pos))
    }

    /// Get player_id by clone_id
    pub fn get_player_by_clone(&self, ball_id: Uuid) -> Option<PlayerId> {
        self.get_ball(ball_id).map(|clone| clone.player_id)
    }
}

impl Manager for PlayerManager {
    type BallType = CloneBall;

    fn add_ball(&mut self, ball: CloneBall) {
        self.base.add_ball(ball);
    }

    fn remove_ball(&mut self, ball_id: Uuid) -> Option<CloneBall> {
        self.base.remove_ball(ball_id)
    }

    fn get_ball(&self, ball_id: Uuid) -> Option<&CloneBall> {
        self.base.get_ball(ball_id)
    }

    fn get_ball_mut(&mut self, ball_id: Uuid) -> Option<&mut CloneBall> {
        self.base.get_ball_mut(ball_id)
    }

    fn get_all_balls(&self) -> Vec<&CloneBall> {
        self.base.get_all_balls()
    }

    fn get_all_balls_mut(&mut self) -> Vec<&mut CloneBall> {
        self.base.get_all_balls_mut()
    }

    fn ball_count(&self) -> usize {
        self.base.ball_count()
    }

    fn init_balls(&mut self, _border: &Border) {
        // Use init_players instead
    }

    fn step(&mut self, border: &Border, _frame_count: usize) {
        // Respawn players who lost all their balls
        let players_to_respawn: Vec<(PlayerId, TeamId)> = self
            .player_info
            .iter()
            .filter(|(_, info)| info.clone_count == 0)
            .map(|(&pid, info)| (pid, info.team_id))
            .collect();

        for (player_id, team_id) in players_to_respawn {
            use rand::Rng;
            let mut rng = rand::rng();
            let x = rng.random_range(10.0..=border.width() - 10.0);
            let y = rng.random_range(10.0..=border.height() - 10.0);

            let clone = CloneBall::new(
                player_id,
                team_id,
                x,
                y,
                self.config.init_score,
                self.config.min_split_radius,
                self.config.min_eject_score,
            );

            self.base.add_ball(clone);
            if let Some(info) = self.player_info.get_mut(&player_id) {
                info.clone_count = 1;
                info.score = self.config.init_score;
            }
        }

        // Calculate center of mass for each player
        let mut player_centers: HashMap<PlayerId, Vec2> = HashMap::new();
        let mut player_total_scores: HashMap<PlayerId, f32> = HashMap::new();

        // First pass: calculate center of mass for each player
        for clone in self.get_all_balls() {
            let entry = player_total_scores.entry(clone.player_id).or_insert(0.0);
            *entry += clone.score();
        }

        // Sync scores and ball counts to PlayerInfo to ensure consistency
        // This fixes any desync from decay or other modifications
        for info in self.player_info.values_mut() {
            if let Some(score) = player_total_scores.get(&info.player_id) {
                info.score = *score;
                // We could also sync clone_count if we counted it, but let's trust incremental update for count
                // or verifying it separately. For now, just score which decays.
            }
        }

        for clone in self.get_all_balls() {
            let position = clone.position();
            let score = clone.score();
            let total_score = player_total_scores
                .get(&clone.player_id)
                .copied()
                .unwrap_or(1.0);

            if total_score > 0.0 {
                let weighted_pos = position * score;
                let entry = player_centers
                    .entry(clone.player_id)
                    .or_insert(Vec2::new(0.0, 0.0));
                *entry += weighted_pos / total_score;
            }
        }

        // Second pass: step all clones with proper centripetal force
        for clone in self.get_all_balls_mut() {
            let center_of_mass = player_centers.get(&clone.player_id).copied();
            clone.step_with_centripetal(border, center_of_mass);
        }

        // Apply score decay
        self.apply_decay();
    }
}
