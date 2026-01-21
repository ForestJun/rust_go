//! # Agent trait

use crate::core::Action;
use crate::env::PlayerObservation;

/// Agent trait for autonomous players
pub trait Agent {
    /// Choose an action based on the current observation
    ///
    /// # Arguments
    /// * `observation` - Current player observation
    ///
    /// # Returns
    /// The action to take
    fn step(&mut self, observation: &PlayerObservation) -> Action;

    /// Get the agent's name
    fn name(&self) -> &str;

    /// Reset the agent's internal state
    fn reset(&mut self);
}

/// Simple random agent for testing
pub struct RandomAgent {
    name: String,
}

impl RandomAgent {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

impl Default for RandomAgent {
    fn default() -> Self {
        Self::new("random_agent")
    }
}

impl Agent for RandomAgent {
    fn step(&mut self, _observation: &PlayerObservation) -> Action {
        use rand::Rng;
        let mut rng = rand::rng();

        // Random direction
        let dx = rng.random_range(-1.0..=1.0);
        let dy = rng.random_range(-1.0..=1.0);

        // Random action type
        let action_type = if rng.random_bool(0.1) {
            0 // 10% chance to split
        } else if rng.random_bool(0.05) {
            1 // 5% chance to eject
        } else {
            -1 // Otherwise just move
        };

        Action::new(dx, dy, action_type)
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn reset(&mut self) {
        // No state to reset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_random_agent() {
        let mut agent = RandomAgent::default();
        assert_eq!(agent.name(), "random_agent");

        let obs = PlayerObservation {
            rectangle: crate::env::observation::ViewRectangle::new(0.0, 0.0, 10.0, 10.0),
            overlap: crate::env::observation::OverlapObservation::new(),
            team_id: 0,
            score: 1000.0,
            can_eject: true,
            can_split: false,
        };

        let action = agent.step(&obs);
        assert!(action.dx >= -1.0 && action.dx <= 1.0);
        assert!(action.dy >= -1.0 && action.dy <= 1.0);
    }

    #[test]
    fn test_agent_reset() {
        let mut agent = RandomAgent::default();
        agent.reset();
        // Should not panic
    }
}
