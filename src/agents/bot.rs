//! # Bot agent implementation
//!
//! AI bots with different difficulty levels.

use crate::agents::Agent;
use crate::core::Action;
use crate::env::PlayerObservation;
use nalgebra::Vector2;

/// Bot difficulty level
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotLevel {
    /// Level 1: Only tracks nearest food
    Level1,
    /// Level 2: Avoids thorns, then tracks food
    Level2,
    /// Level 3: Full strategy with attacking and splitting
    Level3,
}

/// Bot agent implementation
pub struct BotAgent {
    name: String,
    level: BotLevel,
    action_queue: Vec<Action>,
}

impl BotAgent {
    /// Create a new bot agent
    pub fn new(name: impl Into<String>, level: BotLevel) -> Self {
        Self {
            name: name.into(),
            level,
            action_queue: Vec::new(),
        }
    }

    /// Find nearest food in observation
    fn find_nearest_food(&self, obs: &PlayerObservation) -> Option<Vector2<f32>> {
        obs.overlap.food
            .iter()
            .min_by(|a, b| {
                let dist_a = self.distance_to_center(a.position[0], a.position[1], obs);
                let dist_b = self.distance_to_center(b.position[0], b.position[1], obs);
                dist_a.partial_cmp(&dist_b).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|food| Vector2::new(food.position[0], food.position[1]))
    }

    /// Find nearest thorn in observation
    fn find_nearest_thorn(&self, obs: &PlayerObservation) -> Option<Vector2<f32>> {
        obs.overlap.thorns
            .iter()
            .min_by(|a, b| {
                let dist_a = self.distance_to_center(a.position[0], a.position[1], obs);
                let dist_b = self.distance_to_center(b.position[0], b.position[1], obs);
                dist_a.partial_cmp(&dist_b).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|thorn| Vector2::new(thorn.position[0], thorn.position[1]))
    }

    /// Find nearest edible clone (smaller than player's clones)
    fn find_nearest_edible(&self, obs: &PlayerObservation) -> Option<Vector2<f32>> {
        obs.overlap.clone
            .iter()
            .filter(|clone| {
                // Filter for clones from other teams that are smaller
                clone.team_id != obs.team_id && clone.score < obs.score
            })
            .min_by(|a, b| {
                let dist_a = self.distance_to_center(a.position[0], a.position[1], obs);
                let dist_b = self.distance_to_center(b.position[0], b.position[1], obs);
                dist_a.partial_cmp(&dist_b).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|clone| Vector2::new(clone.position[0], clone.position[1]))
    }

    /// Calculate distance from view center to a point
    fn distance_to_center(&self, x: f32, y: f32, obs: &PlayerObservation) -> f32 {
        let cx = (obs.rectangle.x_min + obs.rectangle.x_max) / 2.0;
        let cy = (obs.rectangle.y_min + obs.rectangle.y_max) / 2.0;
        let dx = x - cx;
        let dy = y - cy;
        (dx * dx + dy * dy).sqrt()
    }

    /// Calculate direction to a target
    fn direction_to(&self, target: Vector2<f32>, obs: &PlayerObservation) -> Vector2<f32> {
        let cx = (obs.rectangle.x_min + obs.rectangle.x_max) / 2.0;
        let cy = (obs.rectangle.y_min + obs.rectangle.y_max) / 2.0;
        let direction = Vector2::new(target.x - cx, target.y - cy);
        if direction.magnitude() > 0.0 {
            direction.normalize()
        } else {
            Vector2::new(1.0, 0.0)
        }
    }

    /// Level 1 strategy: track nearest food
    fn step_level1(&mut self, obs: &PlayerObservation) -> Action {
        if let Some(food_pos) = self.find_nearest_food(obs) {
            let direction = self.direction_to(food_pos, obs);
            Action::move_only(direction.x, direction.y)
        } else {
            // Random direction if no food visible
            Action::move_only(1.0, 0.0)
        }
    }

    /// Level 2 strategy: avoid thorns, then find food
    fn step_level2(&mut self, obs: &PlayerObservation) -> Action {
        // Check if there's a nearby thorn to avoid
        if let Some(thorn_pos) = self.find_nearest_thorn(obs) {
            let dist = self.distance_to_center(thorn_pos.x, thorn_pos.y, obs);
            if dist < 5.0 {
                // Move away from thorn
                let direction = -self.direction_to(thorn_pos, obs);
                return Action::move_only(direction.x, direction.y);
            }
        }

        // Otherwise find food
        if let Some(food_pos) = self.find_nearest_food(obs) {
            let direction = self.direction_to(food_pos, obs);
            Action::move_only(direction.x, direction.y)
        } else {
            Action::move_only(1.0, 0.0)
        }
    }

    /// Level 3 strategy: attack, split, eject
    fn step_level3(&mut self, obs: &PlayerObservation) -> Action {
        // If we have many clones and are big, consider splitting
        let clone_count = obs.overlap.clone.iter()
            .filter(|c| c.team_id == obs.team_id)
            .count();

        // If can split and have opportunity, split
        if obs.can_split && clone_count < 8 && obs.score > 2000.0 {
            if let Some(edible_pos) = self.find_nearest_edible(obs) {
                let direction = self.direction_to(edible_pos, obs);
                return Action::split(direction.x, direction.y);
            }
        }

        // If can eject and there's a target to push, eject
        if obs.can_eject {
            if let Some(thorn_pos) = self.find_nearest_thorn(obs) {
                let dist = self.distance_to_center(thorn_pos.x, thorn_pos.y, obs);
                if dist < 8.0 && dist > 3.0 {
                    let direction = self.direction_to(thorn_pos, obs);
                    return Action::eject(direction.x, direction.y);
                }
            }
        }

        // Otherwise use level 2 strategy
        self.step_level2(obs)
    }
}

impl Agent for BotAgent {
    fn step(&mut self, obs: &PlayerObservation) -> Action {
        // Use queued action if available
        if let Some(action) = self.action_queue.pop() {
            return action;
        }

        // Generate action based on level
        match self.level {
            BotLevel::Level1 => self.step_level1(obs),
            BotLevel::Level2 => self.step_level2(obs),
            BotLevel::Level3 => self.step_level3(obs),
        }
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn reset(&mut self) {
        self.action_queue.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::observation::{ViewRectangle, OverlapObservation, BallObservation};

    #[test]
    fn test_bot_creation() {
        let bot = BotAgent::new("test_bot", BotLevel::Level1);
        assert_eq!(bot.name(), "test_bot");
        assert_eq!(bot.level, BotLevel::Level1);
    }

    #[test]
    fn test_bot_step() {
        let mut bot = BotAgent::new("test_bot", BotLevel::Level1);

        let obs = PlayerObservation {
            rectangle: ViewRectangle::new(0.0, 0.0, 10.0, 10.0),
            overlap: {
                let mut overlap = OverlapObservation::new();
                overlap.food.push(BallObservation {
                    position: [5.0, 5.0],
                    radius: 0.5,
                    score: 100.0,
                });
                overlap
            },
            team_id: 0,
            score: 1000.0,
            can_eject: false,
            can_split: false,
        };

        let action = bot.step(&obs);
        assert!(action.dx >= -1.0 && action.dx <= 1.0);
        assert!(action.dy >= -1.0 && action.dy <= 1.0);
    }

    #[test]
    fn test_bot_reset() {
        let mut bot = BotAgent::new("test_bot", BotLevel::Level3);
        bot.action_queue.push(Action::move_only(1.0, 0.0));
        bot.reset();
        assert!(bot.action_queue.is_empty());
    }
}
