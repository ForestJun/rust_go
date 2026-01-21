//! # Quadtree collision detection
//!
//! Spatial partitioning using quadtrees for O(n log n) collision detection.

use crate::balls::Ball;
use crate::collision::{CollisionDetector, CollisionResult, balls_collide};
use std::collections::HashMap;
use uuid::Uuid;

/// Quadtree collision detection (rebuild each frame)
#[derive(Debug)]
pub struct QuadTreeCollisionDetection {
    root: Option<QuadNode>,
    max_depth: usize,
    max_items: usize,
    border: (f32, f32, f32, f32), // min_x, min_y, max_x, max_y
}

impl QuadTreeCollisionDetection {
    pub fn new(max_depth: usize, max_items: usize, width: f32, height: f32) -> Self {
        Self {
            root: None,
            max_depth,
            max_items,
            border: (0.0, 0.0, width, height),
        }
    }

    pub fn from_config(config: &crate::core::CollisionDetectionConfig, width: f32, height: f32) -> Self {
        Self::new(
            config.quadtree_max_depth,
            config.quadtree_max_num,
            width,
            height,
        )
    }

    fn build_tree(&mut self, balls: &[&dyn Ball]) {
        let mut root = QuadNode::new(self.border, 0);
        for ball in balls {
            root.insert(*ball, self.max_depth, self.max_items);
        }
        self.root = Some(root);
    }
}

impl CollisionDetector for QuadTreeCollisionDetection {
    fn detect_collisions(
        &mut self,
        query_balls: &[&dyn Ball],
        gallery_balls: &[&dyn Ball],
    ) -> CollisionResult {
        // Rebuild the tree with gallery balls
        self.build_tree(gallery_balls);

        let mut result = HashMap::new();

        if let Some(ref root) = self.root {
            for query in query_balls {
                let mut collisions = Vec::new();
                let query_id = query.ball_id();

                // Query the quadtree for potential collisions
                let mut candidates = Vec::new();
                root.query_candidates(*query, &mut candidates);

                // Verify actual collisions
                for candidate_id in candidates {
                    if query_id == candidate_id {
                        continue;
                    }
                    // Find the candidate ball
                    if let Some(candidate) = gallery_balls.iter().find(|b| b.ball_id() == candidate_id) {
                        if balls_collide(*query, *candidate) {
                            collisions.push(candidate_id);
                        }
                    }
                }

                if !collisions.is_empty() {
                    result.insert(query_id, collisions);
                }
            }
        }

        result
    }

    fn reset(&mut self) {
        self.root = None;
    }

    fn name(&self) -> &'static str {
        "quadtree"
    }
}

/// Quadtree node
#[derive(Debug)]
struct QuadNode {
    bounds: (f32, f32, f32, f32), // min_x, min_y, max_x, max_y
    depth: usize,
    items: Vec<QuadItem>,
    children: Option<Box<[QuadNode; 4]>>,
}

#[derive(Debug, Clone)]
struct QuadItem {
    ball_id: Uuid,
    position: (f32, f32),
    radius: f32,
}

impl QuadNode {
    fn new(bounds: (f32, f32, f32, f32), depth: usize) -> Self {
        Self {
            bounds,
            depth,
            items: Vec::new(),
            children: None,
        }
    }

    /// Insert a ball into the quadtree
    /// Returns true if the ball was inserted (fits in this node or a child)
    fn insert(&mut self, ball: &dyn Ball, max_depth: usize, max_items: usize) -> bool {
        let item = QuadItem {
            ball_id: ball.ball_id(),
            position: (ball.position().x, ball.position().y),
            radius: ball.radius(),
        };

        // Check if ball fits in this node's bounds (with radius padding)
        if !self.contains(&item) {
            return false;
        }

        // If children exist, try to insert into them first
        if let Some(ref mut children) = self.children {
            for child in children.iter_mut() {
                if child.insert(ball, max_depth, max_items) {
                    return true;
                }
            }
            // If we couldn't insert into any child, add to this node
            // This can happen when a ball straddles multiple child boundaries
            self.items.push(item);
            return true;
        }

        // No children yet - add to this node
        self.items.push(item);

        // Check if we need to subdivide
        if self.items.len() > max_items && self.depth < max_depth {
            self.subdivide(max_depth, max_items);
        }

        true
    }

    /// Check if an item fits within this node's bounds (with radius padding)
    fn contains(&self, item: &QuadItem) -> bool {
        let (min_x, min_y, max_x, max_y) = self.bounds;
        let (x, y) = item.position;
        let r = item.radius;

        // Check if the ball (with radius) is within or overlaps the bounds
        x + r >= min_x && x - r <= max_x && y + r >= min_y && y - r <= max_y
    }

    /// Subdivide this node into four children and redistribute items
    fn subdivide(&mut self, max_depth: usize, max_items: usize) {
        let (min_x, min_y, max_x, max_y) = self.bounds;
        let mid_x = (min_x + max_x) / 2.0;
        let mid_y = (min_y + max_y) / 2.0;

        // Create four quadrants (NW, NE, SW, SE)
        let children = [
            QuadNode::new((min_x, min_y, mid_x, mid_y), self.depth + 1),
            QuadNode::new((mid_x, min_y, max_x, mid_y), self.depth + 1),
            QuadNode::new((min_x, mid_y, mid_x, max_y), self.depth + 1),
            QuadNode::new((mid_x, mid_y, max_x, max_y), self.depth + 1),
        ];

        self.children = Some(Box::new(children));

        // Redistribute items to children
        let items = std::mem::take(&mut self.items);
        for item in items {
            // Try to insert into a child
            let mut inserted = false;
            for child in self.children.as_mut().unwrap().iter_mut() {
                if child.contains(&item) {
                    // Create a temporary ball reference for insertion
                    let ball_ref = QuadItemAsBall { item: &item };
                    if child.insert_ball_like(&ball_ref, max_depth, max_items) {
                        inserted = true;
                        break;
                    }
                }
            }
            // Keep in parent if doesn't fit completely in any single child
            if !inserted {
                self.items.push(item);
            }
        }
    }

    /// Helper for inserting during subdivision (skips bounds check)
    fn insert_ball_like(&mut self, ball: &QuadItemAsBall, max_depth: usize, max_items: usize) -> bool {
        let item = ball.item.clone();

        // If children exist, try to insert into them first
        if let Some(ref mut children) = self.children {
            for child in children.iter_mut() {
                if child.insert_ball_like(ball, max_depth, max_items) {
                    return true;
                }
            }
            self.items.push(item);
            return true;
        }

        // Add to this node
        self.items.push(item);

        // Check if we need to subdivide
        if self.items.len() > max_items && self.depth < max_depth {
            self.subdivide(max_depth, max_items);
        }

        true
    }

    /// Query for balls that might collide with the given ball
    fn query_candidates(&self, query: &dyn Ball, results: &mut Vec<Uuid>) {
        // Check items in this node
        for item in &self.items {
            let dx = item.position.0 - query.position().x;
            let dy = item.position.1 - query.position().y;
            let dist_sq = dx * dx + dy * dy;
            let radii_sum = item.radius + query.radius();
            if dist_sq < radii_sum * radii_sum {
                results.push(item.ball_id);
            }
        }

        // Recurse into children if they exist
        if let Some(ref children) = self.children {
            for child in children.iter() {
                // Check if query might intersect child bounds (with radius)
                let query_x = query.position().x;
                let query_y = query.position().y;
                let query_r = query.radius();

                if query_x + query_r >= child.bounds.0
                    && query_x - query_r <= child.bounds.2
                    && query_y + query_r >= child.bounds.1
                    && query_y - query_r <= child.bounds.3
                {
                    child.query_candidates(query, results);
                }
            }
        }
    }
}

/// Helper struct to treat QuadItem as a Ball during subdivision
struct QuadItemAsBall<'a> {
    item: &'a QuadItem,
}

impl<'a> Ball for QuadItemAsBall<'a> {
    fn position(&self) -> crate::balls::Vec2 {
        crate::balls::Vec2::new(self.item.position.0, self.item.position.1)
    }

    fn radius(&self) -> f32 {
        self.item.radius
    }

    fn score(&self) -> f32 {
        0.0 // Not used during subdivision
    }

    fn ball_id(&self) -> Uuid {
        self.item.ball_id
    }

    fn ball_type(&self) -> crate::balls::BallType {
        crate::balls::BallType::Food // Dummy type
    }

    fn set_position(&mut self, _x: f32, _y: f32) {
        // Not used during subdivision
    }

    fn set_score(&mut self, _score: f32) {
        // Not used during subdivision
    }

    fn check_border(&mut self, _border: &crate::core::Border) {
        // Not used during subdivision
    }

    fn judge_cover(&self, other: &dyn Ball) -> bool {
        // Not used during subdivision
        let dx = self.item.position.0 - other.position().x;
        let dy = self.item.position.1 - other.position().y;
        let dist_sq = dx * dx + dy * dy;
        let radii_sum = self.item.radius + other.radius();
        dist_sq < radii_sum * radii_sum
    }

    fn move_by(&mut self, _duration: f32) {
        // Not used during subdivision
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quadtree_creation() {
        let detector = QuadTreeCollisionDetection::new(10, 10, 100.0, 100.0);
        assert_eq!(detector.name(), "quadtree");
    }

    #[test]
    fn test_quadtree_detection() {
        let mut detector = QuadTreeCollisionDetection::new(10, 10, 100.0, 100.0);

        let balls = vec![
            crate::balls::FoodBall::new(50.0, 50.0, 100.0),
            crate::balls::FoodBall::new(50.5, 50.0, 100.0),
            crate::balls::FoodBall::new(100.0, 100.0, 100.0),
        ];

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls, &balls_as_balls);

        // First ball should collide with second
        assert!(result.contains_key(&balls[0].ball_id()));
    }

    #[test]
    fn test_quadtree_subdivision() {
        // Create a small tree that will force subdivision
        let mut detector = QuadTreeCollisionDetection::new(5, 5, 100.0, 100.0);

        // Create many balls close together to trigger subdivision and collisions
        let balls: Vec<_> = (0..20)
            .map(|i| {
                // Place balls very close to each other
                let x = 50.0 + (i % 4) as f32 * 0.1; // 0.1 spacing = collision
                let y = 50.0 + (i / 4) as f32 * 0.1;
                crate::balls::FoodBall::new(x, y, 100.0)
            })
            .collect();

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls, &balls_as_balls);

        // Should detect collisions between adjacent balls
        assert!(!result.is_empty());
    }

    #[test]
    fn test_quadtree_ball_at_boundary() {
        // Test balls that straddle child boundaries
        let mut detector = QuadTreeCollisionDetection::new(10, 4, 100.0, 100.0);

        let balls = vec![
            // Ball at center (straddles all 4 children)
            crate::balls::FoodBall::new(50.0, 50.0, 2000.0), // Large radius
            crate::balls::FoodBall::new(50.5, 50.5, 100.0),
        ];

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls, &balls_as_balls);

        // Both balls should collide
        assert!(result.contains_key(&balls[0].ball_id()));
    }
}
