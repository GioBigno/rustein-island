#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

use ap_2026_common_code::shared::{Seed, ShipId};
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
    order.rotate_left(1);
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
