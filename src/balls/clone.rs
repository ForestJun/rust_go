//! # Clone ball implementation
//!
//! Clone balls are controlled by players and can split, eject spores, and eat other balls.

use crate::balls::{Ball, BallType, BaseBall, Vec2};
use crate::core::Border;
use uuid::Uuid;

/// Clone ball - player controlled ball
#[derive(Debug, Clone)]
pub struct CloneBall {
    /// Base ball properties
    pub base: BaseBall,

    /// Player ID that owns this clone ball
    pub player_id: Uuid,

    /// Team ID
    pub team_id: usize,

    /// Player action direction (normalized)
    pub action_direction: Vec2,

    /// Whether this ball can split
    pub can_split: bool,

    /// Whether this ball can eject spores
    pub can_eject: bool,

    /// Frames since last split (for rigid collision)
    pub frame_since_last_split: usize,

    /// Frames before recombination is allowed (default: 400)
    pub recombine_frame: usize,

    /// Game: decay velocity after split (14 frames to 0)
    pub split_velocity_decay_frames: usize,

    /// Game: decay velocity after eating thorns (20 frames to 0)
    pub thorns_velocity_decay_frames: usize,

    /// Initial velocity magnitude for decay (from split or thorns)
    pub decay_velocity_magnitude: f32,

    /// Flag indicating if this ball hit the border in the last step
    pub hit_border: bool,

    /// Last non-zero movement direction (for ejecting spores when stationary)
    pub facing_direction: Vec2,
}

impl CloneBall {
    /// Create a new clone ball for a player
    pub fn new(
        player_id: Uuid,
        team_id: usize,
        x: f32,
        y: f32,
        score: f32,
        _min_split_radius: f32,
        _min_eject_score: f32,
    ) -> Self {
        let mut ball = Self {
            base: BaseBall::new(BallType::Clone, x, y, score),
            player_id,
            team_id,
            action_direction: Vec2::new(0.0, 0.0),
            can_split: false, // Will be updated by update_abilities
            can_eject: false, // Will be updated by update_abilities

            frame_since_last_split: 0,
            recombine_frame: {
                use rand::Rng;
                rand::rng().random_range(0..=360)
            },
            split_velocity_decay_frames: 0,
            thorns_velocity_decay_frames: 0,
            decay_velocity_magnitude: 0.0,
            hit_border: false,
            facing_direction: Vec2::new(1.0, 0.0), // Default facing right
        };
        ball.update_abilities();
        ball
    }

    /// Create from an existing ball (for splitting)
    pub fn from_parent(parent: &CloneBall, new_position: Vec2, score_fraction: f32) -> Self {
        let new_score = parent.score() * score_fraction;
        let mut clone = Self::new(
            parent.player_id,
            parent.team_id,
            new_position.x,
            new_position.y,
            new_score,
            0.0,
            0.0,
        );
        clone.action_direction = parent.action_direction;
        clone.facing_direction = parent.facing_direction; // Inherit facing direction
        clone.update_abilities();

        // Game: split gives initial velocity (95 + 19 * radius) / 7
        // Direction is away from center (same as split direction)
        let split_dir = parent.action_direction;
        let initial_speed = (95.0 + 19.0 * clone.radius()) / 7.0;
        clone.base.velocity = split_dir * initial_speed;
        clone.decay_velocity_magnitude = initial_speed;
        clone.split_velocity_decay_frames = 14; // Game: split_vel_zero_frame = 14

        clone
    }

    /// Create from eating thorns (with explosion split)
    pub fn from_thorns_split(
        player_id: Uuid,
        team_id: usize,
        position: Vec2,
        score: f32,
        explosion_direction: Vec2,
    ) -> Self {
        let mut clone = Self::new(player_id, team_id, position.x, position.y, score, 0.0, 0.0);

        // Face the explosion direction
        if explosion_direction.magnitude() > 0.001 {
            clone.facing_direction = explosion_direction.normalize();
        }
        clone.update_abilities();

        // Game: thorns split gives initial velocity (260 - 20 * radius) / 7
        let initial_speed = (260.0 - 20.0 * clone.radius()) / 7.0;
        clone.base.velocity = explosion_direction * initial_speed;
        clone.decay_velocity_magnitude = initial_speed;
        clone.thorns_velocity_decay_frames = 20; // Game: decay over 20 frames

        clone
    }

    /// Set player action direction (normalized)
    /// Set player action direction (clamped to magnitude 1.0)
    pub fn set_action_direction(&mut self, direction: Vec2) {
        let mag = direction.magnitude();
        if mag > 1.0 {
            // Normalize if greater than 1.0 (clamping to unit circle)
            self.action_direction = direction / mag;
        } else if mag > 0.001 {
            // Accept as-is if within unit circle (analog control)
            self.action_direction = direction;
        } else {
            self.action_direction = Vec2::new(0.0, 0.0);
        }
    }

    /// Split this ball into two
    pub fn split(&mut self) -> Option<Self> {
        if !self.can_split {
            return None;
        }

        // Each half gets 50% of the score
        let half_score = self.score() * 0.5;
        self.set_score(half_score);

        // Create new ball at offset position
        let offset = self.action_direction * self.radius();
        let new_position = self.base.position + offset;

        let mut new_ball = Self::from_parent(self, new_position, 1.0);

        // Reset frame counts for both balls (prevents immediate fusion)
        self.frame_since_last_split = 0;
        new_ball.frame_since_last_split = 0;

        Some(new_ball)
    }

    /// Eject a spore ball
    /// Game: only need score >= eject_score_min (3200), spore costs 1400 score
    pub fn eject(&mut self) -> Option<super::SporeBall> {
        // Game: only check can_eject (score >= 3200)
        if !self.can_eject {
            return None;
        }

        // Game: spore costs 1400 score
        const SPORE_COST: f32 = 1400.0;

        // Reduce score
        self.add_score(-SPORE_COST);

        // Create spore in action direction (or current velocity direction if no action)
        let eject_dir = if self.action_direction.magnitude() > 0.01 {
            self.action_direction
        } else if self.base.velocity.magnitude() > 0.01 {
            self.base.velocity.normalize()
        } else {
            self.facing_direction
        };

        // Game: position = clone_position + direction * (clone_radius + spore_radius)
        let spore = super::SporeBall::ejected_from_edge(
            self.base.position,
            self.base.radius,
            eject_dir,
            self.player_id,
        );

        // Update abilities
        self.update_abilities();

        Some(spore)
    }

    /// Update split/eject abilities based on current score
    pub fn update_abilities(&mut self) {
        // Game values
        const MIN_SPLIT_RADIUS: f32 = 1.289; // split_score_min=3600
        const MIN_EJECT_SCORE: f32 = 3200.0; // eject_score_min=3200
        self.can_split = self.base.radius >= MIN_SPLIT_RADIUS;
        self.can_eject = self.score() >= MIN_EJECT_SCORE;
    }

    /// Apply size decay
    ///
    /// decay_rate is size_decay, typically 0.00001 (0.001%) per frame.
    /// This means new_radius = old_radius * (1.0 - decay_rate).
    pub fn apply_decay(&mut self, decay_rate: f32) {
        if decay_rate <= 0.0 {
            return;
        }

        // Prevent decay if score is too small to avoid negative scores
        if self.score() < 100.0 {
            return;
        }

        let current_radius = self.base.radius;

        // Use curvature-based decay: larger radius (smaller curvature) -> faster decay
        // effective_rate = base_rate * radius = base_rate / curvature
        let effective_rate = decay_rate * current_radius;

        // Apply decay to radius
        let new_radius = current_radius * (1.0 - effective_rate);

        // Convert back to score to maintain consistency
        // This implicitly handles score decay which is faster than radius decay
        use crate::balls::radius_to_score;
        let new_score = radius_to_score(new_radius);

        // Ensure score doesn't drop below a minimum (e.g. initial 10?)
        // Or just let it be handled by logic. Usually rigid body handles min size?
        // Game doesn't seem to have hard min score for decay, but 0 radius is bad.
        // radius_to_score has .max(0.0) protection.

        self.set_score(new_score);
    }

    /// Increment frame since last split
    pub fn increment_frame_count(&mut self) {
        self.frame_since_last_split += 1;
    }

    /// Reset frame count (for newly split balls)
    pub fn reset_frame_count(&mut self) {
        self.frame_since_last_split = 0;
    }

    /// Judge if this ball should have rigid collision with another
    /// Game logic: if either ball's frame_since_last_split < recombine_frame
    pub fn judge_rigid(&self, other: &CloneBall) -> bool {
        self.frame_since_last_split < self.recombine_frame
            || other.frame_since_last_split < other.recombine_frame
    }

    /// Apply rigid body collision with another ball (same player only)
    /// This separates overlapping balls to prevent sticking
    pub fn rigid_collision(&mut self, other: &mut CloneBall) -> bool {
        // Only same player balls have rigid collision
        if self.player_id != other.player_id {
            return false;
        }

        // Only apply if recombination time hasn't passed
        if !self.judge_rigid(other) {
            return false;
        }

        let dx = other.position().x - self.position().x;
        let dy = other.position().y - self.position().y;
        let distance = (dx * dx + dy * dy).sqrt();

        let radii_sum = self.radius() + other.radius();

        // Only apply if balls are overlapping
        if distance >= radii_sum {
            return false;
        }

        // Calculate overlap amount
        let overlap = radii_sum - distance;

        // Calculate position correction based on ball scores (larger ball moves less)
        let score_a = self.score();
        let score_b = other.score();
        let total_score = score_a + score_b;

        let ratio_a = score_b / total_score;
        let ratio_b = score_a / total_score;

        // Calculate correction vector
        let correction_x = if distance > 0.001 {
            (dx / distance) * overlap
        } else {
            overlap // Random direction if centers are exactly the same
        };
        let correction_y = if distance > 0.001 {
            (dy / distance) * overlap
        } else {
            0.0
        };

        // Apply correction (move balls apart)
        self.set_position(
            self.position().x - correction_x * ratio_a,
            self.position().y - correction_y * ratio_a,
        );
        other.set_position(
            other.position().x + correction_x * ratio_b,
            other.position().y + correction_y * ratio_b,
        );

        // Ensure balls stay in border (this will be handled by check_border later)
        true
    }

    /// Check if this ball can eat another same-player ball (for fusion)
    /// Returns true if recombination time has passed and balls are touching
    pub fn can_fuse_with(&self, other: &CloneBall) -> bool {
        // Must be same player
        if self.player_id != other.player_id {
            return false;
        }

        // Must have passed recombination time
        if self.frame_since_last_split >= self.recombine_frame
            && other.frame_since_last_split >= other.recombine_frame
        {
            // Check if balls are overlapping
            let dx = other.position().x - self.position().x;
            let dy = other.position().y - self.position().y;
            let distance = (dx * dx + dy * dy).sqrt();
            let radii_sum = self.radius() + other.radius();
            distance < radii_sum
        } else {
            false
        }
    }

    /// Game speed calculation step
    /// This must be called with center_of_mass for proper centripetal force calculation
    pub fn step_with_centripetal(&mut self, border: &Border, center_of_mass: Option<Vec2>) {
        // Game runs at 20 FPS, so dt = 0.05 seconds per frame
        const DT: f32 = 0.05;

        // Handle decay velocity first (from split or thorns)
        let has_decay_velocity =
            self.split_velocity_decay_frames > 0 || self.thorns_velocity_decay_frames > 0;

        if has_decay_velocity {
            // Apply linear decay to existing velocity
            let total_frames = if self.split_velocity_decay_frames > 0 {
                14
            } else {
                20
            };
            let remaining = if self.split_velocity_decay_frames > 0 {
                self.split_velocity_decay_frames
            } else {
                self.thorns_velocity_decay_frames
            };
            let ratio = remaining as f32 / total_frames as f32;
            let current_speed = self.decay_velocity_magnitude * ratio;

            // Preserve direction, update magnitude
            if self.base.velocity.magnitude() > 0.001 {
                let dir = self.base.velocity.normalize();
                self.base.velocity = dir * current_speed;
            }

            // Decrement frame counters
            self.split_velocity_decay_frames = self.split_velocity_decay_frames.saturating_sub(1);
            self.thorns_velocity_decay_frames = self.thorns_velocity_decay_frames.saturating_sub(1);
        } else {
            // No decay velocity - calculate normal velocity
            // 1. Player action acceleration: 100 * normalized_direction (Game acc_weight=100)
            let action_acceleration = self.action_direction * 100.0;
            // Input intensity is the magnitude of the action direction (clamped to [0, 1])
            let input_intensity = self.action_direction.magnitude().min(1.0);

            // 2. Centripetal force (if multiple balls)
            // Game logic:
            // given_acc_center = (centroid - position) / radius
            // if given_acc_center.length() > 1: normalize()
            // acc_given_center = given_acc_center * 10
            let (centripetal_acceleration, centripetal_intensity) =
                if let Some(center) = center_of_mass {
                    let to_center = center - self.base.position;
                    let dist = to_center.magnitude();
                    if dist > 0.001 {
                        let dir = to_center / dist;
                        // Magnitude is distance scaled by radius, capped at 1.0
                        let intensity = (dist / self.base.radius).min(1.0);
                        (dir * intensity * 10.0, intensity)
                    } else {
                        (Vec2::new(0.0, 0.0), 0.0)
                    }
                } else {
                    (Vec2::new(0.0, 0.0), 0.0)
                };

            // Combined acceleration
            let total_acceleration = action_acceleration + centripetal_acceleration;

            // Apply acceleration to velocity (dt = 0.05 seconds per frame at 20 FPS)
            self.base.velocity += total_acceleration * DT;

            // 3. Apply speed limit: (2.35 + 5.66 / radius) * ratio
            // ratio = max(input_intensity, centripetal_intensity)
            // If ratio is 0, max speed is 0 -> stop immediately.
            let ratio = input_intensity.max(centripetal_intensity);
            let speed_limit = (2.35 + 5.66 / self.base.radius) * ratio;

            let current_speed = self.base.velocity.magnitude();
            if current_speed > speed_limit {
                if speed_limit < 0.001 {
                    self.base.velocity = Vec2::new(0.0, 0.0);
                } else {
                    self.base.velocity = self.base.velocity.normalize() * speed_limit;
                }
            }
        }

        // Move using the same dt
        self.move_by(DT);
        self.move_by(DT);

        // Update facing direction if moving
        if self.base.velocity.magnitude() > 0.001 {
            self.facing_direction = self.base.velocity.normalize();
        }

        self.check_border(border);
        self.increment_frame_count();
    }
}

impl Ball for CloneBall {
    fn position(&self) -> Vec2 {
        self.base.position
    }

    fn radius(&self) -> f32 {
        self.base.radius
    }

    fn score(&self) -> f32 {
        self.base.score
    }

    fn ball_id(&self) -> Uuid {
        self.base.id
    }

    fn ball_type(&self) -> BallType {
        BallType::Clone
    }

    fn set_position(&mut self, x: f32, y: f32) {
        self.base.position = Vec2::new(x, y);
    }

    fn set_score(&mut self, score: f32) {
        self.base.set_score(score);
        self.update_abilities();
    }

    fn check_border(&mut self, border: &Border) {
        self.base.check_border(border);
        // Border collision explosion disabled due to infinite loop issues
        // self.hit_border is not set anymore
    }

    fn velocity(&self) -> Vec2 {
        self.base.velocity
    }

    fn move_by(&mut self, duration: f32) {
        self.base.move_by(duration);
    }

    fn step(&mut self, border: &Border) {
        // Call the Game speed calculation step
        self.step_with_centripetal(border, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clone_ball_creation() {
        let player_id = Uuid::new_v4();
        let ball = CloneBall::new(player_id, 0, 50.0, 50.0, 1000.0, 0.755, 1400.0);
        assert_eq!(ball.player_id, player_id);
        assert_eq!(ball.team_id, 0);
        assert_eq!(ball.score(), 1000.0);
    }

    #[test]
    fn test_clone_ball_direction() {
        let player_id = Uuid::new_v4();
        let mut ball = CloneBall::new(player_id, 0, 50.0, 50.0, 1000.0, 0.755, 1400.0);

        ball.set_action_direction(Vec2::new(1.0, 0.0));
        assert_eq!(ball.action_direction, Vec2::new(1.0, 0.0));

        ball.set_action_direction(Vec2::new(2.0, 0.0)); // Should normalize
        assert_eq!(ball.action_direction, Vec2::new(1.0, 0.0));
    }

    #[test]
    fn test_clone_ball_split() {
        let player_id = Uuid::new_v4();
        // Game: needs score >= 3600 to split
        let mut ball = CloneBall::new(player_id, 0, 50.0, 50.0, 5000.0, 0.755, 1400.0);

        let original_score = ball.score();
        let new_ball = ball.split();

        assert!(new_ball.is_some());
        assert!((ball.score() - original_score * 0.5).abs() < 0.1);

        let new_ball = new_ball.unwrap();
        assert_eq!(new_ball.player_id, player_id);
        assert!((new_ball.score() - original_score * 0.5).abs() < 0.1);
    }

    #[test]
    fn test_clone_ball_eject() {
        let player_id = Uuid::new_v4();
        // Game: needs score >= 3200 and >= 1400 to eject spore
        let mut ball = CloneBall::new(player_id, 0, 50.0, 50.0, 5000.0, 0.755, 1400.0);

        let spore = ball.eject();
        assert!(spore.is_some());
        // Spore costs 1400 score
        assert!(ball.score() < 5000.0);
        assert_eq!(spore.unwrap().owner_id, Some(player_id));
    }

    #[test]
    fn test_clone_ball_decay() {
        let player_id = Uuid::new_v4();
        let mut ball = CloneBall::new(player_id, 0, 50.0, 50.0, 2000.0, 0.755, 1400.0);

        let original_score = ball.score();
        // Apply decay 10 times with rate 0.01 (1%) each
        for _ in 0..10 {
            ball.apply_decay(0.01);
        }

        // Score should decrease
        assert!(ball.score() < original_score);
    }
}
