#![deny(unsafe_code)]
#![deny(clippy::pedantic)]
#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

pub mod brain;
pub mod navigation;
pub mod pathfinding;
pub mod state;

pub use state::{IslandRecord, OwnStatus, ShipState, StateError};