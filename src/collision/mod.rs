//! # Collision detection system
//!
//! Multiple algorithms for detecting collisions between balls.

pub mod detector;
pub mod exhaustive;
pub mod hierarchical;
pub mod precision;
pub mod precision_simd;

pub mod quadtree;
pub mod remove_quadtree;

pub use detector::{balls_collide, can_eat, CollisionDetector, CollisionResult};
pub use exhaustive::ExhaustiveCollisionDetection;
pub use hierarchical::HierarchicalCollisionDetection;
pub use precision::Precision as PrecisionCollisionDetection;
pub use precision_simd::PrecisionCollisionDetectionSimd;
pub use quadtree::QuadTreeCollisionDetection;
pub use remove_quadtree::RemoveQuadTreeCollisionDetection;
