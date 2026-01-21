//! # Border handling
//!
//! Map boundary management and coordinate clamping.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Map border boundaries
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Border {
    /// Minimum X coordinate
    pub minx: f32,

    /// Minimum Y coordinate
    pub miny: f32,

    /// Maximum X coordinate
    pub maxx: f32,

    /// Maximum Y coordinate
    pub maxy: f32,
}

impl Border {
    /// Create a new border with the given dimensions
    #[inline]
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            minx: 0.0,
            miny: 0.0,
            maxx: width,
            maxy: height,
        }
    }

    /// Create a new border with custom bounds
    #[inline]
    pub fn from_bounds(minx: f32, miny: f32, maxx: f32, maxy: f32) -> Self {
        Self {
            minx,
            miny,
            maxx,
            maxy,
        }
    }

    /// Get the width of the border
    #[inline]
    pub fn width(&self) -> f32 {
        self.maxx - self.minx
    }

    /// Get the height of the border
    #[inline]
    pub fn height(&self) -> f32 {
        self.maxy - self.miny
    }

    /// Clamp a value to be within the border bounds
    #[inline]
    pub fn clamp_x(&self, x: f32) -> f32 {
        x.clamp(self.minx, self.maxx)
    }

    /// Clamp a value to be within the border bounds
    #[inline]
    pub fn clamp_y(&self, y: f32) -> f32 {
        y.clamp(self.miny, self.maxy)
    }

    /// Clamp center position so that the circle (center + radius) stays within border
    /// Returns clamped position ensuring the circle edge won't exceed border
    #[inline]
    pub fn clamp_x_with_radius(&self, x: f32, radius: f32) -> f32 {
        // Clamp center to [minx + radius, maxx - radius]
        // If radius is larger than border width, clamp to center
        let min_x = self.minx + radius;
        let max_x = self.maxx - radius;
        if min_x > max_x {
            // Ball is larger than border - clamp to center
            (self.minx + self.maxx) / 2.0
        } else {
            x.clamp(min_x, max_x)
        }
    }

    /// Clamp center position so that the circle (center + radius) stays within border
    /// Returns clamped position ensuring the circle edge won't exceed border
    #[inline]
    pub fn clamp_y_with_radius(&self, y: f32, radius: f32) -> f32 {
        // Clamp center to [miny + radius, maxy - radius]
        // If radius is larger than border height, clamp to center
        let min_y = self.miny + radius;
        let max_y = self.maxy - radius;
        if min_y > max_y {
            // Ball is larger than border - clamp to center
            (self.miny + self.maxy) / 2.0
        } else {
            y.clamp(min_y, max_y)
        }
    }

    /// Check if a point is within the border
    #[inline]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.minx && x <= self.maxx && y >= self.miny && y <= self.maxy
    }

    /// Check if a circle (center + radius) is within the border
    #[inline]
    pub fn contains_circle(&self, x: f32, y: f32, radius: f32) -> bool {
        x - radius >= self.minx
            && x + radius <= self.maxx
            && y - radius >= self.miny
            && y + radius <= self.maxy
    }

    /// Get the center point of the border
    #[inline]
    pub fn center(&self) -> (f32, f32) {
        ((self.minx + self.maxx) / 2.0, (self.miny + self.maxy) / 2.0)
    }

    /// Calculate the area of the border
    #[inline]
    pub fn area(&self) -> f32 {
        self.width() * self.height()
    }

    /// Get a random position within the border
    #[inline]
    pub fn random_position(&self) -> (f32, f32) {
        use rand::Rng;
        let mut rng = rand::rng();
        (
            rng.random_range(self.minx..=self.maxx),
            rng.random_range(self.miny..=self.maxy),
        )
    }
}

impl fmt::Display for Border {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Border({:.1}x{:.1}, min=({:.1}, {:.1}), max=({:.1}, {:.1}))",
            self.width(),
            self.height(),
            self.minx,
            self.miny,
            self.maxx,
            self.maxy
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_border_creation() {
        let border = Border::new(100.0, 200.0);
        assert_eq!(border.minx, 0.0);
        assert_eq!(border.miny, 0.0);
        assert_eq!(border.maxx, 100.0);
        assert_eq!(border.maxy, 200.0);
    }

    #[test]
    fn test_border_dimensions() {
        let border = Border::new(100.0, 200.0);
        assert_eq!(border.width(), 100.0);
        assert_eq!(border.height(), 200.0);
        assert_eq!(border.area(), 20000.0);
    }

    #[test]
    fn test_border_clamp() {
        let border = Border::new(100.0, 100.0);
        assert_eq!(border.clamp_x(50.0), 50.0);
        assert_eq!(border.clamp_x(-10.0), 0.0);
        assert_eq!(border.clamp_x(150.0), 100.0);
        assert_eq!(border.clamp_y(50.0), 50.0);
        assert_eq!(border.clamp_y(-10.0), 0.0);
        assert_eq!(border.clamp_y(150.0), 100.0);
    }

    #[test]
    fn test_border_contains() {
        let border = Border::new(100.0, 100.0);
        assert!(border.contains(50.0, 50.0));
        assert!(!border.contains(-10.0, 50.0));
        assert!(!border.contains(150.0, 50.0));
        assert!(border.contains_circle(50.0, 50.0, 10.0));
        assert!(!border.contains_circle(5.0, 5.0, 10.0));
    }

    #[test]
    fn test_border_center() {
        let border = Border::new(100.0, 200.0);
        let (cx, cy) = border.center();
        assert_eq!(cx, 50.0);
        assert_eq!(cy, 100.0);
    }

    #[test]
    fn test_border_display() {
        let border = Border::new(100.0, 200.0);
        let s = format!("{}", border);
        assert!(s.contains("100.0"));
        assert!(s.contains("200.0"));
    }

    #[test]
    fn test_clamp_x_with_radius() {
        let border = Border::new(100.0, 100.0);

        // Normal case: ball fits within border
        // Center at 50, radius 10, should clamp to [10, 90]
        assert_eq!(border.clamp_x_with_radius(50.0, 10.0), 50.0);

        // Too close to left edge: center at 5, radius 10, should clamp to 10
        assert_eq!(border.clamp_x_with_radius(5.0, 10.0), 10.0);

        // Too close to right edge: center at 95, radius 10, should clamp to 90
        assert_eq!(border.clamp_x_with_radius(95.0, 10.0), 90.0);

        // Way outside: center at -20, radius 10, should clamp to 10
        assert_eq!(border.clamp_x_with_radius(-20.0, 10.0), 10.0);

        // Way outside right: center at 150, radius 10, should clamp to 90
        assert_eq!(border.clamp_x_with_radius(150.0, 10.0), 90.0);
    }

    #[test]
    fn test_clamp_y_with_radius() {
        let border = Border::new(100.0, 100.0);

        // Normal case: ball fits within border
        assert_eq!(border.clamp_y_with_radius(50.0, 10.0), 50.0);

        // Too close to top edge: center at 5, radius 10, should clamp to 10
        assert_eq!(border.clamp_y_with_radius(5.0, 10.0), 10.0);

        // Too close to bottom edge: center at 95, radius 10, should clamp to 90
        assert_eq!(border.clamp_y_with_radius(95.0, 10.0), 90.0);

        // Way outside: center at -20, radius 10, should clamp to 10
        assert_eq!(border.clamp_y_with_radius(-20.0, 10.0), 10.0);

        // Way outside bottom: center at 150, radius 10, should clamp to 90
        assert_eq!(border.clamp_y_with_radius(150.0, 10.0), 90.0);
    }

    #[test]
    fn test_clamp_with_radius_larger_than_border() {
        let border = Border::new(100.0, 100.0);

        // Ball is larger than border (radius 60 > border width 100)
        // Should clamp to center of border
        assert_eq!(border.clamp_x_with_radius(50.0, 60.0), 50.0);
        assert_eq!(border.clamp_y_with_radius(50.0, 60.0), 50.0);

        // Even if position is outside, should still clamp to center
        assert_eq!(border.clamp_x_with_radius(0.0, 60.0), 50.0);
        assert_eq!(border.clamp_y_with_radius(200.0, 60.0), 50.0);
    }

    #[test]
    fn test_clamp_with_radius_edge_case() {
        let border = Border::new(100.0, 100.0);

        // Ball exactly fits in border (radius 50)
        // Center should be clamped to exactly 50
        assert_eq!(border.clamp_x_with_radius(50.0, 50.0), 50.0);
        assert_eq!(border.clamp_y_with_radius(50.0, 50.0), 50.0);

        // Attempting to position outside should still clamp to center
        assert_eq!(border.clamp_x_with_radius(10.0, 50.0), 50.0);
        assert_eq!(border.clamp_y_with_radius(90.0, 50.0), 50.0);
    }
}
