//! Clay & Crown rules engine.
//!
//! Everything in here is deterministic: integer positions, a seeded generator, and
//! parallel stages that are pure functions of the previous state. The same config and
//! the same command stream always produce the same world, whatever the thread count.

pub mod ai;
pub mod cmd;
pub mod court;
pub mod defs;
pub mod fall;
pub mod map;
pub mod math;
pub mod path;
pub mod pool;
pub mod shelter;
pub mod stage;
pub mod story;
pub mod trade;
pub mod units;
pub mod world;

pub use cmd::Cmd;
pub use court::{Court, Letter};
pub use defs::*;
pub use fall::{Sky, Triumph, Woe};
pub use map::{Map, MapKind, Node, NodeKind, Terrain};
pub use math::{ONE, Rng, V2};
pub use pool::{Id, Pool};
pub use stage::Exhibit;
pub use story::{Mark, Story, Tale};
pub use trade::Road;
pub use world::*;

/// Simulation steps per second.
pub const TPS: u32 = 20;
