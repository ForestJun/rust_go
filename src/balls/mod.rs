//! # Ball system
//!
//! All ball types: Food, Thorns, Spore, Clone.

pub mod base;
pub mod clone;
pub mod food;
pub mod spore;
pub mod thorns;

pub use base::{Ball, BallType, BaseBall};
pub use clone::CloneBall;
pub use food::FoodBall;
pub use spore::SporeBall;
pub use thorns::ThornsBall;

use nalgebra::Vector2;

/// Type alias for 2D vectors
pub type Vec2 = Vector2<f32>;

/// Score to radius conversion
#[inline]
pub fn score_to_radius(score: f32) -> f32 {
    let val = (score / 100.0) * 0.042 + 0.15;
    val.max(0.0).sqrt()
}

/// Radius to score conversion
#[inline]
pub fn radius_to_score(radius: f32) -> f32 {
    ((radius.powi(2) - 0.15) / 0.042) * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_score_radius_conversion() {
        // Test some known values
        let radius = score_to_radius(100.0);
        assert!((radius - 0.438).abs() < 0.01);

        let score = radius_to_score(0.755);
        assert!((score - 1000.0).abs() < 10.0);

        // Round-trip test
        let original_score = 1500.0;
        let radius = score_to_radius(original_score);
        let recovered_score = radius_to_score(radius);
        assert!((original_score - recovered_score).abs() < 0.1);
    }
}
