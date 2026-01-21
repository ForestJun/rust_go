//! # Game server
//!
//! Main game loop and state management.

use crate::balls::Ball;
use crate::collision::{
    CollisionDetector as CollisionDetectorTrait, ExhaustiveCollisionDetection,
    HierarchicalCollisionDetection, PrecisionCollisionDetection, PrecisionCollisionDetectionSimd,
    QuadTreeCollisionDetection, RemoveQuadTreeCollisionDetection,
};
use crate::core::{Border, CollisionDetectionType, PlayerId, ServerConfig, TeamId};
use crate::managers::{Manager, Managers};
use nalgebra::Vector2;
use std::collections::HashMap;
use uuid::Uuid;

/// Player action
#[derive(Debug, Clone, Copy)]
pub struct Action {
    /// X direction (-1.0 to 1.0)
    pub dx: f32,
    /// Y direction (-1.0 to 1.0)
    pub dy: f32,
    /// Action type: -1 = move only, 0 = split, 1 = eject
    pub action_type: i8,
}

impl Action {
    pub fn new(dx: f32, dy: f32, action_type: i8) -> Self {
        Self {
            dx: dx.clamp(-1.0, 1.0),
            dy: dy.clamp(-1.0, 1.0),
            action_type,
        }
    }

    pub fn move_only(dx: f32, dy: f32) -> Self {
        Self::new(dx, dy, -1)
    }

    pub fn split(dx: f32, dy: f32) -> Self {
        Self::new(dx, dy, 0)
    }

    pub fn eject(dx: f32, dy: f32) -> Self {
        Self::new(dx, dy, 1)
    }

    pub fn direction(&self) -> Vector2<f32> {
        Vector2::new(self.dx, self.dy)
    }
}

/// Collision detector wrapper
pub enum CollisionDetector {
    Exhaustive(ExhaustiveCollisionDetection),
    Precision(PrecisionCollisionDetection),
    PrecisionSimd(PrecisionCollisionDetectionSimd),
    Hierarchical(HierarchicalCollisionDetection),
    QuadTree(QuadTreeCollisionDetection),
    RemoveQuadTree(RemoveQuadTreeCollisionDetection),
}

impl Clone for CollisionDetector {
    fn clone(&self) -> Self {
        match self {
            CollisionDetector::Exhaustive(_) => {
                CollisionDetector::Exhaustive(ExhaustiveCollisionDetection::new())
            }
            CollisionDetector::Precision(_) => CollisionDetector::Precision(
                PrecisionCollisionDetection::new(Border::new(100.0, 100.0), 50),
            ),
            CollisionDetector::PrecisionSimd(_) => CollisionDetector::PrecisionSimd(
                PrecisionCollisionDetectionSimd::new(Border::new(100.0, 100.0), 50, 50),
            ),
            CollisionDetector::Hierarchical(_) => CollisionDetector::Hierarchical(
                HierarchicalCollisionDetection::new(Border::new(100.0, 100.0), 10.0, 3, 4.0),
            ),
            CollisionDetector::QuadTree(_) => {
                CollisionDetector::QuadTree(QuadTreeCollisionDetection::new(10, 10, 100.0, 100.0))
            }
            CollisionDetector::RemoveQuadTree(_) => CollisionDetector::RemoveQuadTree(
                RemoveQuadTreeCollisionDetection::new(10, 10, 100.0, 100.0),
            ),
        }
    }
}

/// Implement CollisionDetector trait for the enum wrapper
impl CollisionDetectorTrait for CollisionDetector {
    fn detect_collisions(
        &mut self,
        query_balls: &[&dyn crate::balls::Ball],
        gallery_balls: &[&dyn crate::balls::Ball],
    ) -> crate::collision::CollisionResult {
        match self {
            CollisionDetector::Exhaustive(detector) => {
                detector.detect_collisions(query_balls, gallery_balls)
            }
            CollisionDetector::Precision(detector) => {
                detector.detect_collisions(query_balls, gallery_balls)
            }
            CollisionDetector::PrecisionSimd(detector) => {
                detector.detect_collisions(query_balls, gallery_balls)
            }
            CollisionDetector::Hierarchical(detector) => {
                detector.detect_collisions(query_balls, gallery_balls)
            }
            CollisionDetector::QuadTree(detector) => {
                detector.detect_collisions(query_balls, gallery_balls)
            }
            CollisionDetector::RemoveQuadTree(detector) => {
                detector.detect_collisions(query_balls, gallery_balls)
            }
        }
    }

    fn reset(&mut self) {
        match self {
            CollisionDetector::Exhaustive(detector) => detector.reset(),
            CollisionDetector::Precision(detector) => detector.reset(),
            CollisionDetector::PrecisionSimd(detector) => detector.reset(),
            CollisionDetector::Hierarchical(detector) => detector.reset(),
            CollisionDetector::QuadTree(detector) => detector.reset(),
            CollisionDetector::RemoveQuadTree(detector) => detector.reset(),
        }
    }

    fn name(&self) -> &'static str {
        match self {
            CollisionDetector::Exhaustive(_) => "exhaustive",
            CollisionDetector::Precision(_) => "precision",
            CollisionDetector::PrecisionSimd(_) => "precision_simd",
            CollisionDetector::Hierarchical(_) => "hierarchical",
            CollisionDetector::QuadTree(_) => "quadtree",
            CollisionDetector::RemoveQuadTree(_) => "remove_quadtree",
        }
    }
}

/// Game server
pub struct Server {
    /// Server configuration
    config: ServerConfig,

    /// Map border
    border: Border,

    /// Ball managers
    pub managers: Managers,

    /// Collision detector
    collision_detector: CollisionDetector,

    /// Collision detector pool (pre-allocated for parallel execution, wrapped in Mutex)
    collision_detector_pool: Vec<std::sync::Mutex<CollisionDetector>>,

    /// Current frame count
    frame_count: usize,

    /// Game over flag
    game_over: bool,

    /// Player last scores (for reward calculation)
    last_player_scores: HashMap<PlayerId, f32>,
}

impl Server {
    /// Create a new game server
    pub fn new(config: ServerConfig) -> Self {
        let border = Border::new(
            config.map_width * config.match_ratio,
            config.map_height * config.match_ratio,
        );

        let managers = Managers::new(&config.manager_settings, &border);

        let collision_detector = match config.collision_detection.detection_type {
            CollisionDetectionType::Exhaustive => {
                CollisionDetector::Exhaustive(ExhaustiveCollisionDetection::new())
            }
            CollisionDetectionType::Precision => {
                CollisionDetector::Precision(PrecisionCollisionDetection::from_config(
                    &config.collision_detection,
                    border.width(),
                    border.height(),
                ))
            }
            CollisionDetectionType::PrecisionSimd => {
                CollisionDetector::PrecisionSimd(PrecisionCollisionDetectionSimd::from_config(
                    &config.collision_detection,
                    border.width(),
                    border.height(),
                ))
            }
            CollisionDetectionType::Hierarchical => {
                CollisionDetector::Hierarchical(HierarchicalCollisionDetection::from_config(
                    &config.collision_detection,
                    border.width(),
                    border.height(),
                ))
            }
            CollisionDetectionType::QuadTree => {
                CollisionDetector::QuadTree(QuadTreeCollisionDetection::from_config(
                    &config.collision_detection,
                    border.width(),
                    border.height(),
                ))
            }
            CollisionDetectionType::RemoveQuadTree => {
                CollisionDetector::RemoveQuadTree(RemoveQuadTreeCollisionDetection::from_config(
                    &config.collision_detection,
                    border.width(),
                    border.height(),
                ))
            }
            CollisionDetectionType::SpatialHash => {
                // Fallback to quadtree for now
                CollisionDetector::QuadTree(QuadTreeCollisionDetection::from_config(
                    &config.collision_detection,
                    border.width(),
                    border.height(),
                ))
            }
        };

        // Create collision detector pool for parallel execution (5 detectors wrapped in Mutex)
        let collision_detector_pool: Vec<std::sync::Mutex<CollisionDetector>> = (0..5)
            .map(|_| std::sync::Mutex::new(collision_detector.clone()))
            .collect();

        let mut server = Self {
            config,
            border,
            managers,
            collision_detector,
            collision_detector_pool,
            frame_count: 0,
            game_over: false,
            last_player_scores: HashMap::new(),
        };

        server.reset();
        server
    }

    pub fn new_with_seed(config: ServerConfig, seed: u64) -> Self {
        use rand::SeedableRng;
        let _rng = rand::rngs::StdRng::seed_from_u64(seed);
        Self::new(config)
    }

    /// Reset the game
    pub fn reset(&mut self) {
        self.frame_count = 0;
        self.game_over = false;
        self.last_player_scores.clear();

        // Initialize all managers
        self.managers.food.init_balls(&self.border);
        self.managers.thorns.init_balls(&self.border);
        self.managers.spore.init_balls(&self.border);
        self.managers.player.init_players(
            self.config.team_num,
            self.config.player_num_per_team,
            &self.border,
        );

        // Store initial scores
        for info in self.managers.player.get_all_player_info() {
            self.last_player_scores.insert(info.player_id, info.score);
        }
    }

    /// Step one frame of the game
    pub fn step_one_frame(&mut self, actions: HashMap<PlayerId, Action>) -> HashMap<PlayerId, f32> {
        if self.game_over {
            return HashMap::new();
        }

        // 1. Process player actions
        self.process_actions(actions);

        // 2. Update all manager states
        self.managers.step_all(&self.border, self.frame_count);

        // 3. Adjust same-player balls (rigid collision + fusion)
        self.adjust_player_balls();

        // 4. Handle collisions
        self.handle_collisions();

        // 5. Calculate rewards
        let rewards = self.calculate_rewards();

        // 6. Update frame count
        self.frame_count += 1;

        // Check game over
        if self.frame_count >= self.config.frame_limit {
            self.game_over = true;
        }

        rewards
    }

    /// Get current frame count
    pub fn frame_count(&self) -> usize {
        self.frame_count
    }

    /// Check if game is over
    pub fn is_game_over(&self) -> bool {
        self.game_over
    }

    /// Get border
    pub fn border(&self) -> &Border {
        &self.border
    }

    /// Process player actions
    fn process_actions(&mut self, actions: HashMap<PlayerId, Action>) {
        // First, collect all clone IDs for each player
        let mut player_clones: HashMap<PlayerId, Vec<Uuid>> = HashMap::new();
        for clone in self.managers.player.get_all_clones() {
            player_clones
                .entry(clone.player_id)
                .or_insert_with(Vec::new)
                .push(clone.ball_id());
        }

        for (player_id, action) in actions {
            // Get all clone IDs for this player
            let clone_ids = match player_clones.get(&player_id) {
                Some(ids) => ids,
                None => continue,
            };

            match action.action_type {
                -1 => {
                    // Move only - set action direction for all clones
                    let direction = action.direction();
                    for clone_id in clone_ids {
                        if let Some(clone) = self.managers.player.get_clone_mut(*clone_id) {
                            clone.set_action_direction(direction);
                        }
                    }
                }
                0 => {
                    // Split - split clones toward the direction
                    let direction = action.direction();

                    // Check global limit for this player to decide mode
                    let limit = self.config.manager_settings.player_manager.max_clone_num;
                    let current_count = self
                        .managers
                        .player
                        .get_player_info(player_id)
                        .map(|i| i.clone_count)
                        .unwrap_or(0);

                    if current_count >= limit {
                        // LIMIT REACHED MODE: Redistribution Strategy
                        // Explode smallest N balls to allow splitting largest N balls.
                        // N = min(count / 2, limit / 2).

                        // 1. Collect and Sort clones by score
                        let mut balls: Vec<(uuid::Uuid, f32)> = Vec::with_capacity(clone_ids.len());

                        // Pass 1: Set Direction for all and collect scores
                        for clone_id in clone_ids {
                            if let Some(clone) = self.managers.player.get_clone_mut(*clone_id) {
                                clone.set_action_direction(direction);
                                balls.push((*clone_id, clone.score()));
                            }
                        }

                        // Sort Ascending (Smallest first)
                        balls.sort_by(|a, b| {
                            a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)
                        });

                        let count = balls.len();
                        let half_limit = limit / 2;
                        let ops = (count / 2).min(half_limit);

                        // 2. Explode Smalls (First 'ops' balls)
                        // We use a constant for spore score threshold/cost
                        const SPORE_SCORE: f32 = 1400.0;

                        for (id, score) in balls.iter().take(ops) {
                            // Get position/radius for explosion
                            if let Some(clone) = self.managers.player.get_clone(*id) {
                                let pos = clone.position();
                                let rad = clone.radius();

                                if *score >= SPORE_SCORE {
                                    let s_count = (score / SPORE_SCORE).floor() as usize;
                                    for _ in 0..s_count {
                                        let spore = crate::balls::SporeBall::ejected_from_edge(
                                            pos, rad, direction, player_id,
                                        );
                                        self.managers.spore.add_ball(spore);
                                    }
                                }
                            }
                            // Remove the ball
                            self.managers.player.remove_clone(*id);
                        }

                        // 3. Split Bigs (Last 'ops' balls)
                        // We iterate from the end to get the largest ones
                        for (id, _) in balls.iter().skip(count - ops).rev() {
                            // We must re-check if clone exists (it should, we didn't remove bigs)
                            if let Some(clone) = self.managers.player.get_clone_mut(*id) {
                                // Try to split
                                if let Some(new_clone) = clone.split() {
                                    // We don't check limit here because we just made room by removing 'ops' balls
                                    // and we are adding at most 'ops' balls.
                                    self.managers.player.add_clone(player_id, new_clone);
                                }
                            }
                        }
                    } else {
                        // STANDARD MODE: Split as many as possible until limit
                        for clone_id in clone_ids {
                            // Check count dynamically inside loop
                            let can_split = self
                                .managers
                                .player
                                .get_player_info(player_id)
                                .map(|i| i.clone_count < limit)
                                .unwrap_or(false);

                            if let Some(clone) = self.managers.player.get_clone_mut(*clone_id) {
                                clone.set_action_direction(direction);

                                if can_split {
                                    if let Some(new_clone) = clone.split() {
                                        self.managers.player.add_clone(player_id, new_clone);
                                    }
                                }
                            }
                        }
                    }
                }
                1 => {
                    // Eject spore - eject spores from clones toward the direction
                    let direction = action.direction();
                    for clone_id in clone_ids {
                        if let Some(clone) = self.managers.player.get_clone_mut(*clone_id) {
                            clone.set_action_direction(direction);
                            if let Some(spore) = clone.eject() {
                                self.managers.spore.add_ball(spore);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Adjust player balls (rigid collision + fusion)
    fn adjust_player_balls(&mut self) {
        // Get all clone balls
        let clone_balls: Vec<_> = self
            .managers
            .player
            .get_all_clones()
            .into_iter()
            .map(|c| (c.ball_id(), c.clone()))
            .collect();

        // Build spatial index for clone balls
        let mut spatial_index = std::collections::HashMap::new();
        for (id, clone) in &clone_balls {
            let radius = clone.radius();
            spatial_index.insert(*id, (clone.position().x, clone.position().y, radius));
        }

        // Detect collisions between clone balls of same player
        let mut collision_detector = crate::collision::ExhaustiveCollisionDetection::new();
        let clone_balls_as_balls: Vec<&dyn crate::balls::Ball> = clone_balls
            .iter()
            .map(|(_, b)| b as &dyn crate::balls::Ball)
            .collect();
        let clone_clone_collisions = collision_detector
            .detect_collisions(&clone_balls_as_balls[..], &clone_balls_as_balls[..]);

        // Process collisions
        let mut processed_pairs = std::collections::HashSet::new();
        for (id_a, ids) in &clone_clone_collisions {
            for id_b in ids {
                let pair = if id_a < id_b {
                    (*id_a, *id_b)
                } else {
                    (*id_b, *id_a)
                };
                if processed_pairs.contains(&pair) {
                    continue;
                }
                processed_pairs.insert(pair);

                // Check if they belong to same player
                let player_a = self.managers.player.get_player_by_clone(*id_a);
                let player_b = self.managers.player.get_player_by_clone(*id_b);
                if player_a.is_some() && player_a == player_b {
                    // Check if we should apply rigid collision (push apart)
                    let should_push = {
                        let clone_a = self.managers.player.get_clone(*id_a);
                        let clone_b = self.managers.player.get_clone(*id_b);
                        match (clone_a, clone_b) {
                            (Some(a), Some(b)) => a.judge_rigid(b),
                            _ => false,
                        }
                    };

                    if should_push {
                        // Rigid collision - get positions first, then modify
                        let (pos_a, pos_b, r_a, r_b) = {
                            let clone_a = self.managers.player.get_clone(*id_a);
                            let clone_b = self.managers.player.get_clone(*id_b);
                            match (clone_a, clone_b) {
                                (Some(a), Some(b)) => {
                                    (a.position(), b.position(), a.radius(), b.radius())
                                }
                                _ => continue,
                            }
                        };

                        let dx = pos_b.x - pos_a.x;
                        let dy = pos_b.y - pos_a.y;
                        let dist = (dx * dx + dy * dy).sqrt();

                        let overlap = r_a + r_b - dist;
                        if overlap > 0.0 {
                            let nx = if dist > 0.001 { dx / dist } else { 1.0 };
                            let ny = if dist > 0.001 { dy / dist } else { 0.0 };

                            // Move clone_a
                            if let Some(clone_a) = self.managers.player.get_clone_mut(*id_a) {
                                clone_a.set_position(
                                    pos_a.x - nx * overlap * 0.5,
                                    pos_a.y - ny * overlap * 0.5,
                                );
                            }

                            // Move clone_b
                            if let Some(clone_b) = self.managers.player.get_clone_mut(*id_b) {
                                clone_b.set_position(
                                    pos_b.x + nx * overlap * 0.5,
                                    pos_b.y + ny * overlap * 0.5,
                                );
                            }
                        }
                    }
                }
            }
        }

        // Fusion: merge overlapping clone balls
        let mut to_remove = Vec::new();
        for (id_a, ids) in &clone_clone_collisions {
            for id_b in ids {
                if to_remove.contains(id_a) || to_remove.contains(id_b) {
                    continue;
                }

                let player_a = self.managers.player.get_player_by_clone(*id_a);
                let player_b = self.managers.player.get_player_by_clone(*id_b);
                if player_a.is_some() && player_a == player_b {
                    // Check if they can fuse (recombine time passed + touching)
                    // Get scores and fusion status
                    let (can_fuse, score_a, score_b) = {
                        let clone_a = self.managers.player.get_clone(*id_a);
                        let clone_b = self.managers.player.get_clone(*id_b);
                        match (clone_a, clone_b) {
                            (Some(a), Some(b)) => (a.can_fuse_with(b), a.score(), b.score()),
                            _ => (false, 0.0, 0.0),
                        }
                    };

                    if can_fuse {
                        // Merge into the larger ball (or arbitrary if equal)
                        // Note: can_fuse_with is symmetric
                        if score_a >= score_b {
                            // clone_a eats clone_b
                            if let Some(clone_a) = self.managers.player.get_clone_mut(*id_a) {
                                clone_a.set_score((score_a + score_b).min(
                                    self.config.manager_settings.player_manager.max_ball_score,
                                ));
                                to_remove.push(*id_b);
                            }
                        } else {
                            // clone_b eats clone_a
                            if let Some(clone_b) = self.managers.player.get_clone_mut(*id_b) {
                                clone_b.set_score((score_a + score_b).min(
                                    self.config.manager_settings.player_manager.max_ball_score,
                                ));
                                to_remove.push(*id_a);
                            }
                        }
                    } else {
                        // Standard eating (large eats small even if rigid) - usually disabled for same player in Game?
                        // Actually in Game/Agar.io, you can't eat your own cells unless they are ready to merge.
                        // So checking can_fuse is sufficient. If they can't fuse, they can't eat each other.
                        // But wait, can_eat (size based) is distinct from fusion (timer based)?
                        // Usually NO. Same player collision is strictly governed by recombine time.
                        // If timer not expired -> rigid collision.
                        // If timer expired -> fusion.
                        // So we don't need the old can_eat logic here at all.
                    }
                }
            }
        }

        // Remove eaten clones
        for id in to_remove {
            self.managers.player.remove_clone(id);
        }
    }

    /// Handle collisions between all ball types
    fn handle_collisions(&mut self) {
        // Get all balls
        let foods = self.managers.food.get_all_balls();
        let thorns = self.managers.thorns.get_all_balls();
        let spores = self.managers.spore.get_all_balls();
        let clones = self.managers.player.get_all_clones();

        // Convert to trait objects
        let foods_as_balls: Vec<&dyn crate::balls::Ball> = foods
            .iter()
            .map(|&b| b as &dyn crate::balls::Ball)
            .collect();
        let thorns_as_balls: Vec<&dyn crate::balls::Ball> = thorns
            .iter()
            .map(|&b| b as &dyn crate::balls::Ball)
            .collect();
        let spores_as_balls: Vec<&dyn crate::balls::Ball> = spores
            .iter()
            .map(|&b| b as &dyn crate::balls::Ball)
            .collect();
        let clones_as_balls: Vec<&dyn crate::balls::Ball> = clones
            .iter()
            .map(|&b| b as &dyn crate::balls::Ball)
            .collect();

        // Run collision detection in parallel using crossbeam and pre-allocated detector pool
        let (
            clone_food_collisions,
            clone_thorns_collisions,
            clone_spore_collisions,
            spore_thorns_collisions,
            clone_clone_collisions,
        ) = {
            use crossbeam::channel::unbounded;

            // Create channels for results
            let (tx, rx) = unbounded();

            // Prepare data for parallel processing
            let clones_ref = &clones_as_balls[..];
            let foods_ref = &foods_as_balls[..];
            let thorns_ref = &thorns_as_balls[..];
            let spores_ref = &spores_as_balls[..];

            // Use rayon scope with pre-allocated detectors (using Mutex)
            rayon::scope(|s| {
                // Thread 1: Clone vs Food
                {
                    let tx = tx.clone();
                    let det_mutex = &self.collision_detector_pool[0];
                    s.spawn(move |_| {
                        let mut det = det_mutex.lock().unwrap();
                        let collisions = det.detect_collisions(clones_ref, foods_ref);
                        tx.send((0, collisions)).unwrap();
                    });
                }

                // Thread 2: Clone vs Clone
                {
                    let tx = tx.clone();
                    let det_mutex = &self.collision_detector_pool[1];
                    s.spawn(move |_| {
                        let mut det = det_mutex.lock().unwrap();
                        let collisions = det.detect_collisions(clones_ref, clones_ref);
                        tx.send((1, collisions)).unwrap();
                    });
                }

                // Thread 3: Clone vs Thorns
                {
                    let tx = tx.clone();
                    let det_mutex = &self.collision_detector_pool[2];
                    s.spawn(move |_| {
                        let mut det = det_mutex.lock().unwrap();
                        let collisions = det.detect_collisions(clones_ref, thorns_ref);
                        tx.send((2, collisions)).unwrap();
                    });
                }

                // Thread 4: Clone vs Spore
                {
                    let tx = tx.clone();
                    let det_mutex = &self.collision_detector_pool[3];
                    s.spawn(move |_| {
                        let mut det = det_mutex.lock().unwrap();
                        let collisions = det.detect_collisions(clones_ref, spores_ref);
                        tx.send((3, collisions)).unwrap();
                    });
                }

                // Thread 5: Spore vs Thorns
                {
                    let tx = tx.clone();
                    let det_mutex = &self.collision_detector_pool[4];
                    s.spawn(move |_| {
                        let mut det = det_mutex.lock().unwrap();
                        let collisions = det.detect_collisions(spores_ref, thorns_ref);
                        tx.send((4, collisions)).unwrap();
                    });
                }
            });

            // Drop the original sender
            drop(tx);

            // Collect results from channel
            let mut results = vec![None; 5];
            for (idx, collision) in rx {
                results[idx] = Some(collision);
            }

            // Extract results in order
            let c_f = results[0].take().unwrap();
            let c_c = results[1].take().unwrap();
            let c_t = results[2].take().unwrap();
            let c_s = results[3].take().unwrap();
            let s_t = results[4].take().unwrap();

            (c_f, c_t, c_s, s_t, c_c)
        };

        // Process collisions
        self.process_clone_food_collisions(clone_food_collisions);
        self.process_clone_thorns_collisions(clone_thorns_collisions);
        self.process_clone_spore_collisions(clone_spore_collisions);
        self.process_spore_thorns_collisions(spore_thorns_collisions);
        self.process_clone_clone_collisions(clone_clone_collisions);

        // Border collision explosion disabled due to infinite loop issues
        // self.process_border_collisions();

        // Refresh managers
        self.managers.food.refresh(&self.border, self.frame_count);
        self.managers.thorns.refresh(&self.border, self.frame_count);
        self.managers.spore.refresh(&self.border, self.frame_count);
    }

    /// Process clone-food collisions
    fn process_clone_food_collisions(&mut self, collisions: crate::collision::CollisionResult) {
        use crate::collision::can_eat;

        for (clone_id, food_ids) in collisions {
            if self.managers.player.get_player_by_clone(clone_id).is_none() {
                continue;
            }

            for food_id in food_ids {
                if let Some(clone) = self.managers.player.get_clone_mut(clone_id) {
                    if let Some(food) = self.managers.food.get_ball(food_id) {
                        if can_eat(clone, food, self.config.eat_ratio) {
                            // Eat food
                            let new_score = (clone.score() + food.score())
                                .min(self.config.manager_settings.player_manager.max_ball_score);
                            clone.set_score(new_score);
                            self.managers.food.remove_ball(food_id);
                        }
                    }
                }
            }
        }
    }

    /// Process clone-clone collisions (different players)
    fn process_clone_clone_collisions(&mut self, collisions: crate::collision::CollisionResult) {
        use crate::collision::can_eat;

        let mut to_remove = Vec::new();
        // Track score gains for updating PlayerInfo immediately
        let mut score_deltas: std::collections::HashMap<crate::core::PlayerId, f32> =
            std::collections::HashMap::new();
        // Since collisions are reported for both query and gallery (if same set),
        // we need to be careful not to process the same pair twice or concurrently.
        // But here we just iterate and check conditions. If one is eaten, it's marked for removal.
        // We might simply process all and see. A ball might eat multiple others, or be eaten.

        let mut eaten_ids = std::collections::HashSet::new();

        for (id_a, ids) in collisions {
            if eaten_ids.contains(&id_a) {
                continue;
            }

            let player_a = self.managers.player.get_player_by_clone(id_a);

            for id_b in ids {
                if eaten_ids.contains(&id_b) || id_a == id_b {
                    continue;
                }

                let player_b = self.managers.player.get_player_by_clone(id_b);

                // Only handle DIFFERENT players here (same player is handled in adjust_player_balls)
                if player_a.is_some() && player_b.is_some() && player_a != player_b {
                    // Check if A eats B or B eats A
                    let (a_eats_b, b_eats_a, score_a, score_b) = {
                        let clone_a = self.managers.player.get_clone(id_a);
                        let clone_b = self.managers.player.get_clone(id_b);
                        match (clone_a, clone_b) {
                            (Some(a), Some(b)) => (
                                can_eat(a, b, self.config.eat_ratio),
                                can_eat(b, a, self.config.eat_ratio),
                                a.score(),
                                b.score(),
                            ),
                            _ => (false, false, 0.0, 0.0),
                        }
                    };

                    if a_eats_b {
                        // A eats B
                        if let Some(clone_a) = self.managers.player.get_clone_mut(id_a) {
                            println!(
                                "Eating: Clone {:?} (Score {}) eats Clone {:?} (Score {})",
                                id_a, score_a, id_b, score_b
                            );
                            clone_a.set_score(
                                (score_a + score_b).min(
                                    self.config.manager_settings.player_manager.max_ball_score,
                                ),
                            );
                            *score_deltas.entry(clone_a.player_id).or_insert(0.0) += score_b;
                            to_remove.push(id_b);
                            eaten_ids.insert(id_b);
                        }
                    } else if b_eats_a {
                        // B eats A
                        if let Some(clone_b) = self.managers.player.get_clone_mut(id_b) {
                            println!(
                                "Eating: Clone {:?} (Score {}) eats Clone {:?} (Score {})",
                                id_b, score_b, id_a, score_a
                            );
                            clone_b.set_score(
                                (score_a + score_b).min(
                                    self.config.manager_settings.player_manager.max_ball_score,
                                ),
                            );
                            *score_deltas.entry(clone_b.player_id).or_insert(0.0) += score_a;
                            to_remove.push(id_a);
                            eaten_ids.insert(id_a);
                            break; // A is eaten, stop processing A
                        }
                    }
                }
            }
        }

        // Apply score updates to PlayerInfo
        if !score_deltas.is_empty() {
            self.managers.player.update_scores(&score_deltas);
        }

        for id in to_remove {
            self.managers.player.remove_clone(id);
        }
    }

    /// Process border collisions (treat like thorns collision)
    fn process_border_collisions(&mut self) {
        // Collect all clones that hit the border
        let border_hit_clones: Vec<uuid::Uuid> = self
            .managers
            .player
            .get_all_balls()
            .iter()
            .filter(|clone| clone.hit_border)
            .map(|clone| clone.ball_id())
            .collect();

        for clone_id in border_hit_clones {
            // Trigger explosion like eating thorns (with 0 thorns score)
            // This will cause split and spore ejection
            let limit = self
                .managers
                .spore
                .max_spores()
                .saturating_sub(self.managers.spore.ball_count());
            if let Some((lost_score, pos)) = self.managers.player.eat_thorns(clone_id, 0.0, limit) {
                // Spawn spores from lost score
                use rand::Rng;
                let mut rng = rand::rng();

                const SPORE_SCORE: f32 = 1400.0;
                let num_spores = (lost_score / SPORE_SCORE) as usize;

                if let Some(player_id) = self.managers.player.get_player_by_clone(clone_id) {
                    for _ in 0..num_spores {
                        let angle = rng.random_range(0.0..std::f32::consts::TAU);
                        let speed = rng.random_range(50.0..150.0);
                        let velocity = crate::balls::Vec2::new(angle.cos(), angle.sin()) * speed;

                        let spore =
                            crate::balls::SporeBall::new(pos.x, pos.y, velocity, Some(player_id));
                        self.managers.spore.add_ball(spore);
                    }
                }
            }

            // Clear the hit_border flag
            if let Some(clone) = self.managers.player.get_clone_mut(clone_id) {
                clone.hit_border = false;
            }
        }
    }

    /// Process clone-thorns collisions
    /// Process clone-thorns collisions
    fn process_clone_thorns_collisions(&mut self, collisions: crate::collision::CollisionResult) {
        use crate::collision::can_eat;

        for (clone_id, thorns_ids) in collisions {
            for thorns_id in thorns_ids {
                // Determine action first to avoid borrowing conflicts
                let (action, thorns_score) = {
                    let clone = self.managers.player.get_clone(clone_id);
                    let thorns = self.managers.thorns.get_ball(thorns_id);
                    match (clone, thorns) {
                        (Some(c), Some(t)) => {
                            if can_eat(c, t, self.config.eat_ratio) {
                                (1, t.score()) // 1: Clone eats Thorns
                            } else {
                                (0, 0.0)
                            }
                        }
                        _ => (0, 0.0),
                    }
                };

                match action {
                    1 => {
                        // Clone eats thorns -> split
                        self.managers.thorns.remove_ball(thorns_id);
                        let limit = self
                            .managers
                            .spore
                            .max_spores()
                            .saturating_sub(self.managers.spore.ball_count());
                        if let Some((lost_score, pos)) =
                            self.managers
                                .player
                                .eat_thorns(clone_id, thorns_score, limit)
                        {
                            // Spawn spores from lost score
                            use rand::Rng;
                            let mut rng = rand::rng();

                            // Approx 1400 score per spore (Game standard)
                            const SPORE_SCORE: f32 = 1400.0;
                            let num_spores = (lost_score / SPORE_SCORE) as usize;

                            // Get owner info for spores
                            if let Some(player_id) =
                                self.managers.player.get_player_by_clone(clone_id)
                            {
                                for _ in 0..num_spores {
                                    // Random explosion direction
                                    let angle = rng.random_range(0.0..std::f32::consts::TAU);
                                    let speed = rng.random_range(50.0..150.0); // High speed explosion with large range
                                    let velocity =
                                        crate::balls::Vec2::new(angle.cos(), angle.sin()) * speed;

                                    // Start slightly offset to avoid immediate collision?
                                    // Actually SporeBall::new takes x,y.
                                    // Let's spawn them at the center of explosion (pos).
                                    // They are ignored by own player for a bit usually? Or standard cooldown?
                                    // Game spores have `initial_speed` logic.
                                    let spore = crate::balls::SporeBall::new(
                                        pos.x,
                                        pos.y,
                                        velocity,
                                        Some(player_id), // The player who ate the thorn owns the spores (or None?)
                                                         // Usually these are "waste" so maybe they belong to the player?
                                                         // If they have owner_id, the player can eat them back immediately?
                                                         // If we don't want immediate eat back, we might need to handle CD or push them out.
                                                         // With high speed, they fly out.
                                    );
                                    self.managers.spore.add_ball(spore);
                                }
                            }
                        }
                    }
                    2 => {
                        // Thorns eats clone -> destroy
                        self.managers.player.remove_clone(clone_id);
                        break; // Clone is gone
                    }
                    _ => {}
                }
            }
        }
    }

    /// Process clone-spore collisions
    fn process_clone_spore_collisions(&mut self, collisions: crate::collision::CollisionResult) {
        use crate::collision::can_eat;

        for (clone_id, spore_ids) in collisions {
            for spore_id in spore_ids {
                if let Some(clone) = self.managers.player.get_clone_mut(clone_id) {
                    if let Some(spore) = self.managers.spore.get_ball(spore_id) {
                        if can_eat(clone, spore, 1.0) {
                            // Eat spore
                            let new_score = (clone.score() + spore.score())
                                .min(self.config.manager_settings.player_manager.max_ball_score);
                            clone.set_score(new_score);
                            self.managers.spore.remove_ball(spore_id);
                        }
                    }
                }
            }
        }
    }

    /// Process spore-thorns collisions
    /// Process spore-thorns collisions
    fn process_spore_thorns_collisions(&mut self, collisions: crate::collision::CollisionResult) {
        use crate::collision::can_eat;

        for (spore_id, thorns_ids) in collisions {
            for thorns_id in thorns_ids {
                // First get spore and thorns data
                // We need spore velocity to apply push to thorns
                let (spore_vel, thorns_eats_spore) = {
                    let spore = self.managers.spore.get_ball(spore_id);
                    let thorns = self.managers.thorns.get_ball(thorns_id);
                    match (spore, thorns) {
                        (Some(s), Some(t)) => (s.velocity(), can_eat(t, s, self.config.eat_ratio)),
                        _ => continue,
                    }
                };

                if thorns_eats_spore {
                    // Thorns eats spore and gets pushed
                    if let Some(thorns) = self.managers.thorns.get_ball_mut(thorns_id) {
                        thorns.apply_push(spore_vel);
                    }

                    // Remove spore
                    self.managers.spore.remove_ball(spore_id);
                    break; // Spore is consumed
                }
            }
        }
    }

    /// Calculate rewards for all players
    fn calculate_rewards(&mut self) -> HashMap<PlayerId, f32> {
        let mut rewards = HashMap::new();

        for info in self.managers.player.get_all_player_info() {
            let current_score = info.score;
            let last_score = self
                .last_player_scores
                .get(&info.player_id)
                .copied()
                .unwrap_or(0.0);
            let reward = current_score - last_score;
            rewards.insert(info.player_id, reward);
            self.last_player_scores
                .insert(info.player_id, current_score);
        }

        rewards
    }

    /// Get observation
    pub fn observation(&self) -> crate::env::Observation {
        // Create observation from server state
        crate::env::Observation::new(self.get_global_state())
    }

    /// Get global state for observation
    fn get_global_state(&self) -> crate::env::GlobalState {
        crate::env::GlobalState {
            leaderboard: self.get_team_scores(),
            border: [
                self.border.minx,
                self.border.miny,
                self.border.maxx,
                self.border.maxy,
            ],
            frame_count: self.frame_count,
            remaining_frames: self.config.frame_limit.saturating_sub(self.frame_count),
        }
    }

    /// Get team scores
    pub fn get_team_scores(&self) -> HashMap<TeamId, f32> {
        self.managers.player.get_team_scores()
    }

    /// Get configuration
    pub fn config(&self) -> &ServerConfig {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_creation() {
        let action = Action::new(0.5, -0.3, 0);
        assert_eq!(action.dx, 0.5);
        assert_eq!(action.dy, -0.3);
        assert_eq!(action.action_type, 0);
    }

    #[test]
    fn test_action_move_only() {
        let action = Action::move_only(1.0, 0.0);
        assert_eq!(action.action_type, -1);
    }

    #[test]
    fn test_action_split() {
        let action = Action::split(0.0, 1.0);
        assert_eq!(action.action_type, 0);
    }

    #[test]
    fn test_action_eject() {
        let action = Action::eject(-1.0, 0.0);
        assert_eq!(action.action_type, 1);
    }

    #[test]
    fn test_thorns_do_not_eat_small_clone() {
        let mut config = ServerConfig::default();
        config.team_num = 1;
        config.player_num_per_team = 1;

        let mut server = Server::new(config);

        // Get the automatically created player info
        let player_info = server.managers.player.get_all_player_info()[0].clone();
        let player_id = player_info.player_id;

        // Clear all clones
        let clones = server.managers.player.get_all_clones();
        let clone_ids: Vec<Uuid> = clones.iter().map(|c| c.ball_id()).collect();
        server.managers.player.remove_clones(&clone_ids);

        // Add small clone
        let clone = crate::balls::CloneBall::new(player_id, 0, 50.0, 50.0, 100.0, 10.0, 10.0);
        let clone_id = clone.ball_id();
        server.managers.player.add_ball(clone);

        // Add big thorn (score 300 vs 100, ratio 3.0 > 1.3)
        let thorns_score = 300.0;
        let thorns = crate::balls::ThornsBall::new(50.0, 50.0, thorns_score);
        server.managers.thorns.add_ball(thorns);

        // Step
        server.step_one_frame(HashMap::new());

        // Verify clone still exists (was not eaten)
        assert!(
            server.managers.player.get_clone(clone_id).is_some(),
            "Clone should not be eaten by thorns"
        );
    }
}
