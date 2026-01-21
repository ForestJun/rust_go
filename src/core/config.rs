//! # Configuration system
//!
//! Server and environment configuration structures.

use serde::{Deserialize, Serialize};

/// Main server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Number of teams
    pub team_num: usize,

    /// Number of players per team
    pub player_num_per_team: usize,

    /// Map width
    pub map_width: f32,

    /// Map height
    pub map_height: f32,

    /// Frame limit for the game
    pub frame_limit: usize,

    /// Frames per second
    pub fps: usize,

    /// Eat ratio (must be >= 1.0 to eat a ball)
    pub eat_ratio: f32,

    /// Collision detection configuration
    pub collision_detection: CollisionDetectionConfig,

    /// Manager settings
    pub manager_settings: ManagerSettings,

    /// Observation settings
    pub obs_settings: ObservationSettings,

    /// Match ratio for scaling
    #[serde(default = "default_match_ratio")]
    pub match_ratio: f32,
}

fn default_match_ratio() -> f32 {
    1.0
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            team_num: 8,
            player_num_per_team: 1,
            map_width: 512.0,
            map_height: 512.0,
            frame_limit: 14400, // 20 minutes at 20fps
            fps: 20,
            eat_ratio: 1.3,
            collision_detection: CollisionDetectionConfig::default(),
            manager_settings: ManagerSettings::default(),
            obs_settings: ObservationSettings::default(),
            match_ratio: 1.0,
        }
    }
}

/// Collision detection configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollisionDetectionConfig {
    /// Collision detection algorithm type
    #[serde(default)]
    pub detection_type: CollisionDetectionType,

    /// Maximum number of balls per quadtree node
    #[serde(default = "default_quadtree_max_num")]
    pub quadtree_max_num: usize,

    /// Maximum depth of quadtree
    #[serde(default = "default_quadtree_max_depth")]
    pub quadtree_max_depth: usize,

    /// Precision for PrecisionCollisionDetection (number of rows)
    #[serde(default = "default_precision_max")]
    pub precision_max: usize,
}

fn default_quadtree_max_num() -> usize {
    10
}

fn default_quadtree_max_depth() -> usize {
    10
}

fn default_precision_max() -> usize {
    64
}

impl Default for CollisionDetectionConfig {
    fn default() -> Self {
        Self {
            detection_type: CollisionDetectionType::QuadTree,
            quadtree_max_num: 10,
            quadtree_max_depth: 10,
            precision_max: 50,
        }
    }
}

/// Collision detection algorithm type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollisionDetectionType {
    /// Exhaustive O(n²) algorithm
    Exhaustive,

    /// Precision-optimized row-based algorithm
    Precision,

    /// Precision ultra-optimized with adaptive parallelization, memory pooling, batch processing, and dynamic precision
    PrecisionSimd,

    /// Hierarchical multi-level grid
    Hierarchical,

    /// Quadtree with rebuild every frame
    QuadTree,

    /// Quadtree with dynamic updates
    RemoveQuadTree,

    /// Spatial hash grid
    SpatialHash,
}

impl Default for CollisionDetectionType {
    fn default() -> Self {
        Self::QuadTree
    }
}

/// Manager settings for all ball types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagerSettings {
    /// Food manager settings
    pub food_manager: BallManagerConfig,

    /// Thorns manager settings
    pub thorns_manager: BallManagerConfig,

    /// Spore manager settings
    pub spore_manager: BallManagerConfig,

    /// Player manager settings
    pub player_manager: PlayerManagerConfig,
}

impl Default for ManagerSettings {
    fn default() -> Self {
        Self {
            food_manager: BallManagerConfig::default_food(),
            thorns_manager: BallManagerConfig::default_thorns(),
            spore_manager: BallManagerConfig::default_spore(),
            player_manager: PlayerManagerConfig::default(),
        }
    }
}

/// Generic ball manager configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BallManagerConfig {
    /// Initial number of balls
    pub num_init: usize,

    /// Minimum number of balls
    pub num_min: usize,

    /// Maximum number of balls
    pub num_max: usize,

    /// Refresh frequency (in frames)
    pub refresh_frame_freq: usize,

    /// Percentage of balls to refresh each time (0.0 - 1.0)
    pub refresh_percent: f32,

    /// Ball-specific settings
    pub ball_settings: BallSettings,
}

impl BallManagerConfig {
    /// Default food manager configuration
    pub fn default_food() -> Self {
        Self {
            num_init: 4096, // Reduced from 65536 for stability
            num_min: 2048,
            num_max: 4096,
            refresh_frame_freq: 8,
            refresh_percent: 0.03,
            ball_settings: BallSettings {
                score_min: 100.0,
                score_max: 100.0,
            },
        }
    }

    /// Default thorns manager configuration
    pub fn default_thorns() -> Self {
        Self {
            num_init: 128,
            num_min: 32,
            num_max: 128,
            refresh_frame_freq: 10,
            refresh_percent: 0.03,
            ball_settings: BallSettings {
                score_min: 10000.0,
                score_max: 15000.0,
            },
        }
    }

    /// Default spore manager configuration
    pub fn default_spore() -> Self {
        Self {
            num_init: 0,
            num_min: 0,
            num_max: 20000,
            refresh_frame_freq: 1,
            refresh_percent: 0.0,
            ball_settings: BallSettings {
                score_min: 1400.0,
                score_max: 1400.0,
            },
        }
    }
}

/// Ball-specific settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BallSettings {
    /// Minimum score
    pub score_min: f32,

    /// Maximum score
    pub score_max: f32,
}

/// Player manager configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerManagerConfig {
    /// Initial player score
    #[serde(default = "default_player_score")]
    pub init_score: f32,

    /// Maximum number of clone balls per player
    #[serde(default = "default_max_clone_num")]
    pub max_clone_num: usize,

    /// Minimum radius for splitting
    #[serde(default = "default_min_split_radius")]
    pub min_split_radius: f32,

    /// Score required for ejecting spores
    #[serde(default = "default_min_eject_score")]
    pub min_eject_score: f32,

    /// Clone ball decay rate
    #[serde(default = "default_decay_rate")]
    pub decay_rate: f32,

    /// Game: maximum number of new clones when eating thorns
    #[serde(default = "default_on_thorns_part_num")]
    pub on_thorns_part_num: usize,

    /// Game: maximum score for each new clone after eating thorns
    /// Game: maximum score for each new clone after eating thorns
    #[serde(default = "default_on_thorns_part_score_max")]
    pub on_thorns_part_score_max: f32,

    /// Maximum score for a clone ball
    #[serde(default = "default_max_ball_score")]
    pub max_ball_score: f32,
}

fn default_on_thorns_part_num() -> usize {
    10
}

fn default_on_thorns_part_score_max() -> f32 {
    f32::MAX
}

fn default_max_ball_score() -> f32 {
    f32::MAX
}

fn default_player_score() -> f32 {
    1000.0
}

fn default_max_clone_num() -> usize {
    // Game: part_num_max = 16, but we allow unlimited clones for testing
    // User requested 256
    256
}

fn default_min_split_radius() -> f32 {
    // Game: split_score_min=3600 corresponds to radius=1.289
    // But we use radius threshold, so calculate radius from score
    ((3600.0_f32 / 100.0) * 0.042 + 0.15).sqrt()
}

fn default_min_eject_score() -> f32 {
    // Game: eject_score_min=3200
    3200.0
}

fn default_decay_rate() -> f32 {
    0.000025
}

impl Default for PlayerManagerConfig {
    fn default() -> Self {
        Self {
            init_score: 1000.0,
            max_clone_num: 256,
            min_split_radius: 1.289, // Game: split_score_min=3600 -> radius=1.289
            min_eject_score: 3200.0, // Game: eject_score_min=3200
            decay_rate: default_decay_rate(),
            on_thorns_part_num: 10,
            on_thorns_part_score_max: default_on_thorns_part_score_max(),
            max_ball_score: default_max_ball_score(),
        }
    }
}

/// Observation settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservationSettings {
    /// Observation type
    #[serde(default)]
    pub obs_type: ObservationType,

    /// Partial observation settings
    #[serde(default)]
    pub partial: PartialObservationConfig,
}

impl Default for ObservationSettings {
    fn default() -> Self {
        Self {
            obs_type: ObservationType::Partial,
            partial: PartialObservationConfig::default(),
        }
    }
}

/// Observation type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservationType {
    /// Partial observation (player view)
    Partial,

    /// Global observation (all-visible)
    All,
}

impl Default for ObservationType {
    fn default() -> Self {
        Self::Partial
    }
}

/// Partial observation configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartialObservationConfig {
    /// Vision type
    #[serde(default)]
    pub vision_type: VisionType,

    /// Minimum vision width
    #[serde(default = "default_vision_x")]
    pub vision_x_min: f32,

    /// Minimum vision height
    #[serde(default = "default_vision_y")]
    pub vision_y_min: f32,

    /// Scale up ratio for vision
    #[serde(default = "default_scale_up")]
    pub scale_up_ratio: f32,
}

fn default_vision_x() -> f32 {
    10.0
}

fn default_vision_y() -> f32 {
    10.0
}

fn default_scale_up() -> f32 {
    1.8
}

impl Default for PartialObservationConfig {
    fn default() -> Self {
        Self {
            vision_type: VisionType::Square,
            vision_x_min: 10.0,
            vision_y_min: 10.0,
            scale_up_ratio: 1.8,
        }
    }
}

/// Vision type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisionType {
    /// Square vision area
    Square,

    /// Circular vision area
    Circle,
}

impl Default for VisionType {
    fn default() -> Self {
        Self::Square
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = ServerConfig::default();
        assert_eq!(config.team_num, 8);
        assert_eq!(config.player_num_per_team, 1);
        assert_eq!(config.eat_ratio, 1.3);
    }

    #[test]
    fn test_serialize_config() {
        let config = ServerConfig::default();
        let json = serde_json::to_string(&config).unwrap();
        let _parsed: ServerConfig = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_custom_config() {
        let config = ServerConfig {
            team_num: 2,
            ..Default::default()
        };
        assert_eq!(config.team_num, 2);
    }
}
