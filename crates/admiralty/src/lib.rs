#![deny(unsafe_code)]
#![deny(clippy::pedantic)]
#![allow(clippy::assert_is_empty)]

use ap_2026_common_code::geometry::Map;
use ap_2026_common_code::messages::harness_prelude::{
    AdmiraltyChannelManager, AdmiraltyMessageManager, AdmiraltyToShip, CommsOutcome,
};
use ap_2026_common_code::shared::{Params, Seed, ShipId};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// Shuffles the ship ids only once, always in the same way for the same seed.
fn conflict_order(game_seed: Seed) -> Vec<ShipId> {
    let mut rng = StdRng::seed_from_u64(game_seed);
    let mut ships: Vec<ShipId> = Vec::new();
    for i in 0..6 {
        ships.push(ShipId(i));
    }
    ships.shuffle(&mut rng);
    ships
}

/// Moves first ship to the end, called after every round.
fn rotate(order: &mut [ShipId]) {
    if !order.is_empty() {
        order.rotate_left(1);
    }
}

/// A ship with no Welcome, and what went wrong.
type FailedSend<T> = (ShipId, CommsOutcome<AdmiraltyToShip<T>>);

/// Sends welcome to every ship and returns the ones that didn't get it.
fn send_welcome<T: Map + Clone + PartialEq + Send>(
    admiralty: &mut AdmiraltyChannelManager<T>,
    params: Params,
    map: &T,
    weather_seed: Seed,
) -> Result<(), Vec<FailedSend<T>>> {
    let mut failed = Vec::new();
    let mut roster: Vec<ShipId> = Vec::new();
    for i in 0..6 {
        roster.push(ShipId(i));
    }
    for &r in &roster {
        let welcome = AdmiraltyToShip::Welcome {
            ship: r,
            roster: roster.clone(),
            params,
            map: map.clone(),
            weather_seed,
        };
        let outcome = admiralty.send_to_ship(r, welcome);
        if !matches!(outcome, CommsOutcome::Success(_)) {
            failed.push((r, outcome));
        }
    }
    if failed.is_empty() {
        return Ok(());
    }
    Err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ap_2026_common_code::geometry::{Cell, DefaultMap, Terrain};
    use ap_2026_common_code::messages::harness_prelude::{
        CommsOutcome, ShipMessageManager, generate_all_channel_managers,
    };

    #[test]
    fn same_order() {
        let first_order = conflict_order(67);
        let second_order = conflict_order(67);
        assert_eq!(first_order, second_order);
    }

    #[test]
    fn all_ships() {
        let order = conflict_order(67);
        assert_eq!(order.len(), 6);
        for i in 0..6 {
            assert!(order.contains(&ShipId(i)));
        }
    }

    #[test]
    fn first_to_last() {
        let mut ships: Vec<ShipId> = Vec::new();
        for i in 0..3 {
            ships.push(ShipId(i));
        }
        rotate(&mut ships);
        assert_eq!(ships, vec![ShipId(1), ShipId(2), ShipId(0)]);
    }

    #[test]
    fn welcome_ships() {
        let (mut admiralty, ships, _) = generate_all_channel_managers::<DefaultMap>(10);
        let mut cells: Vec<(Cell, Terrain)> = Vec::new();
        for c in (Cell { q: 0, r: 0 }.disc(4)) {
            cells.push((c, Terrain::Clear));
        }
        let map = DefaultMap::try_new(4, cells).expect("a valid map of radius 4");
        assert!(send_welcome(&mut admiralty, Params::default(), &map, 67).is_ok());
        for (id, ship) in &ships {
            let message = ship.receive_from_admiralty();
            assert!(matches!(message, CommsOutcome::Success(Some(AdmiraltyToShip::Welcome {ship: s, ..})) if s == *id));
        }
    }

    #[test]
    fn rotate_empty() {
        let mut ships: Vec<ShipId> = Vec::new();
        rotate(&mut ships);
        assert!(ships.is_empty());
    }
}
