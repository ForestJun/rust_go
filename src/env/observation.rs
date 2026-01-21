//! # Observation structures
//!
//! Defines observation types for the environment.

use crate::core::{PlayerId, TeamId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Ball observation data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BallObservation {
    /// Position (x, y)
    pub position: [f32; 2],
    /// Radius
    pub radius: f32,
    /// Score
    pub score: f32,
}

/// Velocity observation (for moving balls)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VelocityObservation {
    /// Position (x, y)
    pub position: [f32; 2],
    /// Radius
    pub radius: f32,
    /// Score
    pub score: f32,
    /// Velocity (vx, vy)
    pub velocity: [f32; 2],
}

/// Clone ball observation (with direction)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloneObservation {
    /// Position (x, y)
    pub position: [f32; 2],
    /// Radius
    pub radius: f32,
    /// Score
    pub score: f32,
    /// Velocity (vx, vy)
    pub velocity: [f32; 2],
    /// Direction (dx, dy)
    pub direction: [f32; 2],
    /// Player ID
    pub player_id: PlayerId,
    /// Team ID
    pub team_id: TeamId,
}

/// Overlap observation (balls in view)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlapObservation {
    /// Food balls in view
    pub food: Vec<BallObservation>,
    /// Thorns balls in view
    pub thorns: Vec<VelocityObservation>,
    /// Spore balls in view
    pub spore: Vec<VelocityObservation>,
    /// Clone balls in view
    pub clone: Vec<CloneObservation>,
}

impl OverlapObservation {
    pub fn new() -> Self {
        Self {
            food: Vec::new(),
            thorns: Vec::new(),
            spore: Vec::new(),
            clone: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.food.is_empty()
            && self.thorns.is_empty()
            && self.spore.is_empty()
            && self.clone.is_empty()
    }

    pub fn total_count(&self) -> usize {
        self.food.len() + self.thorns.len() + self.spore.len() + self.clone.len()
    }
}

impl Default for OverlapObservation {
    fn default() -> Self {
        Self::new()
    }
}

/// View rectangle (for partial observation)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewRectangle {
    /// Minimum X
    pub x_min: f32,
    /// Minimum Y
    pub y_min: f32,
    /// Maximum X
    pub x_max: f32,
    /// Maximum Y
    pub y_max: f32,
}

impl ViewRectangle {
    pub fn new(x_min: f32, y_min: f32, x_max: f32, y_max: f32) -> Self {
        Self {
            x_min,
            y_min,
            x_max,
            y_max,
        }
    }

    pub fn width(&self) -> f32 {
        self.x_max - self.x_min
    }

    pub fn height(&self) -> f32 {
        self.y_max - self.y_min
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x_min && x <= self.x_max && y >= self.y_min && y <= self.y_max
    }
}

/// Player-specific observation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerObservation {
    /// View rectangle
    pub rectangle: ViewRectangle,

    /// Balls in view
    pub overlap: OverlapObservation,

    /// Team ID
    pub team_id: TeamId,

    /// Current score
    pub score: f32,

    /// Whether player can eject spores
    pub can_eject: bool,

    /// Whether player can split
    pub can_split: bool,
}

/// Global state (visible to all players)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalState {
    /// Leaderboard (team_id -> score)
    pub leaderboard: HashMap<TeamId, f32>,

    /// Map border
    pub border: [f32; 4], // [width, height]

    /// Current frame count
    pub frame_count: usize,

    /// Remaining frames
    pub remaining_frames: usize,
}

/// Full observation (global state + player observations)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    /// Global state
    pub global: GlobalState,

    /// Per-player observations
    pub players: HashMap<PlayerId, PlayerObservation>,
}

impl Observation {
    pub fn new(global: GlobalState) -> Self {
        Self {
            global,
            players: HashMap::new(),
        }
    }

    pub fn add_player_obs(&mut self, player_id: PlayerId, obs: PlayerObservation) {
        self.players.insert(player_id, obs);
    }

    pub fn get_player_obs(&self, player_id: PlayerId) -> Option<&PlayerObservation> {
        self.players.get(&player_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_overlap_observation() {
        let overlap = OverlapObservation::new();
        assert!(overlap.is_empty());
        assert_eq!(overlap.total_count(), 0);

        let mut overlap = OverlapObservation::new();
        overlap.food.push(BallObservation {
            position: [0.0, 0.0],
            radius: 1.0,
            score: 100.0,
        });
        assert_eq!(overlap.total_count(), 1);
        assert!(!overlap.is_empty());
    }

    #[test]
    fn test_view_rectangle() {
        let rect = ViewRectangle::new(0.0, 0.0, 10.0, 10.0);
        assert_eq!(rect.width(), 10.0);
        assert_eq!(rect.height(), 10.0);
        assert!(rect.contains(5.0, 5.0));
        assert!(!rect.contains(15.0, 5.0));
    }

    #[test]
    fn test_observation() {
        let global = GlobalState {
            leaderboard: HashMap::new(),
            border: [0.0, 0.0, 100.0, 100.0],
            frame_count: 0,
            remaining_frames: 1000,
        };

        let mut obs = Observation::new(global);
        assert!(obs.players.is_empty());

        let player_id = uuid::Uuid::new_v4();
        let player_obs = PlayerObservation {
            rectangle: ViewRectangle::new(0.0, 0.0, 10.0, 10.0),
            overlap: OverlapObservation::new(),
            team_id: 0,
            score: 1000.0,
            can_eject: true,
            can_split: false,
        };

        obs.add_player_obs(player_id, player_obs);
        assert!(obs.get_player_obs(player_id).is_some());
    }
}
