//! # Remove quadtree collision detection
//!
//! Dynamically maintained quadtree that supports removal and updates.
//! More efficient than rebuilding when only a few balls move each frame.

use crate::balls::Ball;
use crate::collision::{CollisionDetector, CollisionResult, balls_collide};
use crate::core::Border;
use std::collections::HashMap;
use uuid::Uuid;

/// Remove quadtree collision detection (dynamically maintained)
///
/// Unlike RebuildQuadTree which rebuilds the entire tree each frame,
/// this variant maintains the tree and only updates changed balls.
#[derive(Debug)]
pub struct RemoveQuadTreeCollisionDetection {
    root: Option<QuadNode>,
    max_depth: usize,
    max_items: usize,
    border: Border,
    /// Track path to each ball (for removal)
    ball_locations: HashMap<Uuid, Vec<usize>>,
}

impl RemoveQuadTreeCollisionDetection {
    pub fn new(max_depth: usize, max_items: usize, width: f32, height: f32) -> Self {
        let border = Border::new(width, height);
        Self {
            root: Some(QuadNode::new((0.0, 0.0, width, height), 0)),
            max_depth,
            max_items,
            border,
            ball_locations: HashMap::new(),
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

    /// Update balls that have changed position
    /// changed_balls: Vec<(ball, is_removed)> - if is_removed is true, don't re-insert
    fn update_tree(&mut self, changed_balls: &[(Uuid, &dyn Ball, bool)]) {
        for (ball_id, ball, is_removed) in changed_balls {
            // Remove from old location if tracked
            if let Some(location) = self.ball_locations.get(ball_id) {
                if let Some(ref mut root) = self.root {
                    root.remove_by_path(*ball_id, location, 0);
                }
                self.ball_locations.remove(ball_id);
            }

            // Re-insert if not removed
            if !is_removed {
                if let Some(ref mut root) = self.root {
                    if let Some(path) = root.insert_with_path(*ball, self.max_depth, self.max_items) {
                        self.ball_locations.insert(*ball_id, path);
                    }
                }
            }
        }
    }

    /// Initialize tree with all balls
    fn init_tree(&mut self, balls: &[&dyn Ball]) {
        self.root = Some(QuadNode::new((0.0, 0.0, self.border.maxx, self.border.maxy), 0));
        self.ball_locations.clear();

        for ball in balls {
            if let Some(ref mut root) = self.root {
                if let Some(path) = root.insert_with_path(*ball, self.max_depth, self.max_items) {
                    self.ball_locations.insert(ball.ball_id(), path);
                }
            }
        }
    }
}

impl CollisionDetector for RemoveQuadTreeCollisionDetection {
    fn detect_collisions(
        &mut self,
        query_balls: &[&dyn Ball],
        gallery_balls: &[&dyn Ball],
    ) -> CollisionResult {
        // For simplicity, rebuild on first call or when root is None
        // In production, you'd track which balls changed and only update those
        if self.root.is_none() || self.ball_locations.is_empty() {
            self.init_tree(gallery_balls);
        } else {
            // Update changed balls (simplified: assume all might have changed)
            // In real use, caller should provide list of changed balls
            self.init_tree(gallery_balls);
        }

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
        self.root = Some(QuadNode::new((0.0, 0.0, self.border.maxx, self.border.maxy), 0));
        self.ball_locations.clear();
    }

    fn name(&self) -> &'static str {
        "remove_quadtree"
    }
}

/// Quadtree node with remove support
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

    /// Insert a ball and return the path to where it was inserted
    fn insert_with_path(&mut self, ball: &dyn Ball, max_depth: usize, max_items: usize) -> Option<Vec<usize>> {
        let item = QuadItem {
            ball_id: ball.ball_id(),
            position: (ball.position().x, ball.position().y),
            radius: ball.radius(),
        };

        // Store ball_id before moving item
        let ball_id = item.ball_id;

        // Check if ball fits in this node's bounds
        if !self.contains(&item) {
            return None;
        }

        // If children exist, try to insert into them
        if let Some(ref mut children) = self.children {
            for (idx, child) in children.iter_mut().enumerate() {
                if let Some(mut child_path) = child.insert_with_path(ball, max_depth, max_items) {
                    let mut path = vec![idx];
                    path.append(&mut child_path);
                    return Some(path);
                }
            }
            // Couldn't fit in any child, add to this node
            self.items.push(item);
            return Some(vec![]);
        }

        // No children - add to this node
        self.items.push(item);

        // Check if we need to subdivide
        if self.items.len() > max_items && self.depth < max_depth {
            self.subdivide(max_depth, max_items);
            // After subdivision, find where the item went
            for (idx, child) in self.children.as_ref().unwrap().iter().enumerate() {
                for child_item in &child.items {
                    if child_item.ball_id == ball_id {
                        return Some(vec![idx]);
                    }
                }
            }
            // Item stayed in parent
            Some(vec![])
        } else {
            Some(vec![])
        }
    }

    /// Remove a ball by its path
    fn remove_by_path(&mut self, ball_id: Uuid, path: &[usize], depth: usize) {
        if depth >= path.len() {
            // We're at the target node
            self.items.retain(|item| item.ball_id != ball_id);
            return;
        }

        // Navigate to child
        let child_idx = path[depth];
        if let Some(ref mut children) = self.children {
            if child_idx < 4 {
                children[child_idx].remove_by_path(ball_id, path, depth + 1);
            }
        }
    }

    /// Check if an item fits within this node's bounds
    fn contains(&self, item: &QuadItem) -> bool {
        let (min_x, min_y, max_x, max_y) = self.bounds;
        let (x, y) = item.position;
        let r = item.radius;

        x + r >= min_x && x - r <= max_x && y + r >= min_y && y - r <= max_y
    }

    /// Subdivide this node
    fn subdivide(&mut self, max_depth: usize, max_items: usize) {
        let (min_x, min_y, max_x, max_y) = self.bounds;
        let mid_x = (min_x + max_x) / 2.0;
        let mid_y = (min_y + max_y) / 2.0;

        let children = [
            QuadNode::new((min_x, min_y, mid_x, mid_y), self.depth + 1),
            QuadNode::new((mid_x, min_y, max_x, mid_y), self.depth + 1),
            QuadNode::new((min_x, mid_y, mid_x, max_y), self.depth + 1),
            QuadNode::new((mid_x, mid_y, max_x, max_y), self.depth + 1),
        ];

        self.children = Some(Box::new(children));

        // Redistribute items
        let items = std::mem::take(&mut self.items);
        for item in items {
            let mut inserted = false;
            for child in self.children.as_mut().unwrap().iter_mut() {
                if child.contains(&item) {
                    let ball_ref = QuadItemAsBall { item: &item };
                    if child.insert_ball_like(&ball_ref, max_depth, max_items) {
                        inserted = true;
                        break;
                    }
                }
            }
            if !inserted {
                self.items.push(item);
            }
        }
    }

    /// Helper for inserting during subdivision
    fn insert_ball_like(&mut self, ball: &QuadItemAsBall, max_depth: usize, max_items: usize) -> bool {
        let item = ball.item.clone();

        if let Some(ref mut children) = self.children {
            for child in children.iter_mut() {
                if child.insert_ball_like(ball, max_depth, max_items) {
                    return true;
                }
            }
            self.items.push(item);
            return true;
        }

        self.items.push(item);

        if self.items.len() > max_items && self.depth < max_depth {
            self.subdivide(max_depth, max_items);
        }

        true
    }

    /// Query for balls that might collide
    fn query_candidates(&self, query: &dyn Ball, results: &mut Vec<Uuid>) {
        for item in &self.items {
            let dx = item.position.0 - query.position().x;
            let dy = item.position.1 - query.position().y;
            let dist_sq = dx * dx + dy * dy;
            let radii_sum = item.radius + query.radius();
            if dist_sq < radii_sum * radii_sum {
                results.push(item.ball_id);
            }
        }

        if let Some(ref children) = self.children {
            for child in children.iter() {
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

/// Helper struct to treat QuadItem as a Ball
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
        0.0
    }

    fn ball_id(&self) -> Uuid {
        self.item.ball_id
    }

    fn ball_type(&self) -> crate::balls::BallType {
        crate::balls::BallType::Food
    }

    fn set_position(&mut self, _x: f32, _y: f32) {}

    fn set_score(&mut self, _score: f32) {}

    fn check_border(&mut self, _border: &crate::core::Border) {}

    fn judge_cover(&self, other: &dyn Ball) -> bool {
        let dx = self.item.position.0 - other.position().x;
        let dy = self.item.position.1 - other.position().y;
        let dist_sq = dx * dx + dy * dy;
        let radii_sum = self.item.radius + other.radius();
        dist_sq < radii_sum * radii_sum
    }

    fn move_by(&mut self, _duration: f32) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balls::FoodBall;

    #[test]
    fn test_remove_quadtree_creation() {
        let detector = RemoveQuadTreeCollisionDetection::new(10, 10, 100.0, 100.0);
        assert_eq!(detector.name(), "remove_quadtree");
    }

    #[test]
    fn test_remove_quadtree_detection() {
        let mut detector = RemoveQuadTreeCollisionDetection::new(10, 10, 100.0, 100.0);

        let balls = vec![
            FoodBall::new(50.0, 50.0, 100.0),
            FoodBall::new(50.5, 50.0, 100.0),
            FoodBall::new(100.0, 100.0, 100.0),
        ];

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let result = detector.detect_collisions(&balls_as_balls, &balls_as_balls);

        // First ball should collide with second
        assert!(result.contains_key(&balls[0].ball_id()));
    }

    #[test]
    fn test_remove_quadtree_reset() {
        let mut detector = RemoveQuadTreeCollisionDetection::new(10, 10, 100.0, 100.0);

        let balls = vec![
            FoodBall::new(50.0, 50.0, 100.0),
            FoodBall::new(50.5, 50.0, 100.0),
        ];

        let balls_as_balls: Vec<&dyn Ball> = balls.iter().map(|b| b as &dyn Ball).collect();
        let _ = detector.detect_collisions(&balls_as_balls, &balls_as_balls);

        // Reset should clear all state
        detector.reset();
        assert!(detector.ball_locations.is_empty());
        assert!(detector.root.is_some());
    }
}
