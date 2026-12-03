#![deny(unsafe_code)]
#![deny(clippy::pedantic)]
//! The `ship` crate: our group's Ship.
//!
//! [`state`] is the Ship's memory. It is pure and has no channels: the adapter that talks to the
//! Admiralty translates messages into calls on [`ShipState`].

pub mod state;

pub use state::{IslandRecord, OwnStatus, ShipState, StateError};
