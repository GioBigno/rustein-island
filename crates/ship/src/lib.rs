#![deny(unsafe_code)]
#![deny(clippy::pedantic)]
//! The `ship` crate: our group's Ship.
//!
//! [`ShipState`] is the Ship's memory. It is pure and has no channels: the adapter that talks to the
//! Admiralty translates messages into calls on it. Only certain Clues, given by an Island, filter
//! its candidates.

mod runner;
mod state;

pub use runner::{ShipExit, run_ship};
pub use state::{IslandRecord, OwnStatus, ShipState, StateError};

pub mod navigation;
pub mod pathfinding;
pub mod protocol;
