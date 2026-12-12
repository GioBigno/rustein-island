//! The `ship` crate: our group's Ship.
//!
//! [`state`] is the Ship's memory. It is pure and has no channels: the adapter that talks to the
//! Admiralty translates messages into calls on [`ShipState`].
//!
//! [`brain`] decides, from that memory, which action to submit each round.
#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

mod runner;

pub use runner::{ShipExit, run_ship};
pub use state::{IslandRecord, OwnStatus, ShipState, StateError};

pub mod brain;
pub mod navigation;
pub mod pathfinding;
pub mod protocol;
pub mod state;
