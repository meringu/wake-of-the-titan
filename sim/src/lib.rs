//! The rules of the game and the protocol that keeps phones in step.
//!
//! Every phone runs `Sim` on the same inputs and must get the same result, so this crate only uses whole numbers, its
//! own seeded random numbers, and collections with a fixed order.

pub mod bot;
pub mod heroes;
pub mod map;
pub mod math;
pub mod net;
mod sim;

pub use heroes::{Kind, UPGRADES, Upgrade};
pub use math::V;
pub use sim::*;
