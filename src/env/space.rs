//! # Space definitions
//!
//! Defines action and observation spaces for the environment.

use serde::{Deserialize, Serialize};

/// Space type for actions and observations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpaceType {
    /// Discrete space (n choices)
    Discrete { n: usize },
    /// Continuous box space
    Box { low: Vec<f32>, high: Vec<f32>, shape: Vec<usize> },
    /// Multi-discrete space (multiple discrete choices)
    MultiDiscrete { nvec: Vec<usize> },
    /// Multi-binary space
    MultiBinary { n: usize },
    /// Text space
    Text,
    /// Dict space (heterogeneous spaces)
    Dict,
}

/// Space definition
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Space {
    /// Space type
    #[serde(flatten)]
    pub space_type: SpaceType,

    /// Optional description
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl Space {
    /// Create a discrete space
    pub fn discrete(n: usize) -> Self {
        Self {
            space_type: SpaceType::Discrete { n },
            description: None,
        }
    }

    /// Create a box space
    pub fn box_space(low: Vec<f32>, high: Vec<f32>) -> Self {
        let shape = vec![low.len()];
        Self {
            space_type: SpaceType::Box { low, high, shape },
            description: None,
        }
    }

    /// Create a 2D box space (for continuous actions)
    pub fn box_2d(low: f32, high: f32) -> Self {
        Self::box_space(vec![low, low], vec![high, high])
    }

    /// Create a 3D box space (for continuous actions + discrete action type)
    pub fn box_3d(low: f32, high: f32) -> Self {
        Self::box_space(vec![low, low, low], vec![high, high, high])
    }

    /// Create a multi-discrete space
    pub fn multi_discrete(nvec: Vec<usize>) -> Self {
        Self {
            space_type: SpaceType::MultiDiscrete { nvec },
            description: None,
        }
    }

    /// Get the space type
    pub fn space_type(&self) -> &SpaceType {
        &self.space_type
    }

    /// Check if this space contains a value
    pub fn contains(&self, value: &SpaceValue) -> bool {
        match (&self.space_type, value) {
            (SpaceType::Discrete { n }, SpaceValue::Discrete(v)) => *v < *n,
            (SpaceType::Box { low, high, .. }, SpaceValue::Continuous(v)) => {
                v.iter().zip(low.iter().zip(high.iter())).all(|(x, (&l, &h))| *x >= l && *x <= h)
            }
            _ => false,
        }
    }

    /// Get the dimension of this space
    pub fn dim(&self) -> Option<usize> {
        match &self.space_type {
            SpaceType::Discrete { .. } => Some(1),
            SpaceType::Box { shape, .. } => Some(shape.iter().product()),
            SpaceType::MultiDiscrete { nvec } => Some(nvec.len()),
            SpaceType::MultiBinary { n } => Some(*n),
            _ => None,
        }
    }
}

/// Values that can be in a space
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SpaceValue {
    Discrete(usize),
    Continuous(Vec<f32>),
    MultiDiscrete(Vec<usize>),
    MultiBinary(Vec<u8>),
}

/// Convenience type for discrete space
pub type Discrete = Space;

/// Convenience type for box space
pub struct Box {
    pub low: Vec<f32>,
    pub high: Vec<f32>,
}

impl Box {
    pub fn new(low: Vec<f32>, high: Vec<f32>) -> Self {
        Self { low, high }
    }

    pub fn to_space(&self) -> Space {
        Space::box_space(self.low.clone(), self.high.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_discrete_space() {
        let space = Space::discrete(5);
        assert!(space.contains(&SpaceValue::Discrete(3)));
        assert!(!space.contains(&SpaceValue::Discrete(5)));
        assert_eq!(space.dim(), Some(1));
    }

    #[test]
    fn test_box_space() {
        let space = Space::box_2d(-1.0, 1.0);
        assert!(space.contains(&SpaceValue::Continuous(vec![0.0, 0.0])));
        assert!(space.contains(&SpaceValue::Continuous(vec![-1.0, 1.0])));
        assert!(!space.contains(&SpaceValue::Continuous(vec![2.0, 0.0])));
        assert_eq!(space.dim(), Some(2));
    }

    #[test]
    fn test_box_convenience() {
        let box_space = Box::new(vec![-1.0, -1.0], vec![1.0, 1.0]);
        let space = box_space.to_space();
        assert!(space.contains(&SpaceValue::Continuous(vec![0.0, 0.0])));
    }

    #[test]
    fn test_space_serialization() {
        let space = Space::discrete(10);
        let json = serde_json::to_string(&space).unwrap();
        let _parsed: Space = serde_json::from_str(&json).unwrap();
    }
}
