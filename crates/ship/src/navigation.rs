#![allow(unused_imports, unused_variables, dead_code, clippy::needless_pass_by_value)]
use std::collections::BTreeSet;

use ap_2026_common_code::geometry::{Cell, Map, Terrain};
use ap_2026_common_code::shared::{Round, Seed};

use crate::pathfinding::{Action, DIRECTIONS, PlanEnv, State, plan};

/// How many rounds ahead `next_step` plans. A bound keeps the search finite
/// when the target is unreachable.
const HORIZON: Round = 64;

/// What the Ship should do this round to get to its destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextStep {
    /// The Ship is already on the destination.
    Arrived,
    /// Sail to this neighbouring cell.
    Move(Cell),
    /// Stay put this round: the best plan starts by waiting.
    Hold,
    /// No plan reaches the destination within the planning horizon.
    Unreachable,
}

/// What the Ship should do this round to get closer to `to`.
///
/// Land, cliffs and cells outside the map are never entered. Rocks are
/// entered only if the detour costs more than `rock_cost`. Cells in
/// `occupied` are avoided for the next round only: rivals are expected to
/// move, so the caller replans every round.
///
/// Returns [`NextStep::Arrived`] if `from == to`, [`NextStep::Hold`] if the
/// best plan starts by staying put, and [`NextStep::Unreachable`] if `to`
/// cannot be reached within `HORIZON` rounds.
///
/// # Panics
///
/// Always panics for now, as it is not implemented yet. Once implemented, it
/// panics in the cases listed for `plan`.
pub fn next_step(
    map: &impl Map,
    from: Cell,
    to: Cell,
    current_round: Round,
    weather_seed: Seed,
    occupied: &BTreeSet<Cell>,
    rock_cost: u32,
) -> NextStep {
    todo!()
}

/// The water cells next to any of `island_cells`: where a Ship can moor.
/// The result is sorted, so iteration is deterministic.
pub fn anchorage_cells(map: &impl Map, island_cells: impl IntoIterator<Item = Cell>) -> BTreeSet<Cell> {
    island_cells
        .into_iter()
        .flat_map(|island| DIRECTIONS.map(|d| island.neighbour(d)))
        .filter(|&cell| map.is_water(cell))
        .collect()
}

/// The hex distance from `from` to the nearest of `anchorages`, or `None`
/// if there are none. A lower bound on the real path length: it ignores
/// wind, rocks and other Ships.
#[must_use]
pub fn anchorage_distance(from: Cell, anchorages: &BTreeSet<Cell>) -> Option<u32> {
    anchorages.iter().map(|&anchorage| from.distance(anchorage)).min()
}

#[cfg(test)]
mod tests {
    use ap_2026_common_code::shared::IslandId;

    use super::*;

    /// A map of clear water, except for the listed cells.
    struct TestMap {
        radius: u32,
        terrain: Vec<(Cell, Terrain)>,
    }

    impl Map for TestMap {
        fn radius(&self) -> u32 {
            self.radius
        }

        fn terrain(&self, cell: Cell) -> Option<Terrain> {
            if !self.contains(cell) {
                return None;
            }
            let listed = self.terrain.iter().find(|(c, _)| *c == cell);
            Some(listed.map_or(Terrain::Clear, |&(_, t)| t))
        }
    }

    fn cell(q: i32, r: i32) -> Cell {
        Cell { q, r }
    }

    fn island() -> Terrain {
        Terrain::Island(IslandId(0))
    }

    fn map(terrain: Vec<(Cell, Terrain)>) -> TestMap {
        TestMap { radius: 3, terrain }
    }

    #[test]
    fn anchorage_cells_surround_a_single_island_cell() {
        let land = cell(0, 0);
        let found = anchorage_cells(&map(vec![(land, island())]), [land]);
        assert_eq!(found, BTreeSet::from(land.neighbours()));
    }

    #[test]
    fn anchorage_cells_exclude_land_and_do_not_repeat_shared_water() {
        let land = [cell(0, 0), cell(1, 0)];
        let found = anchorage_cells(&map(land.map(|c| (c, island())).to_vec()), land);
        // Two adjacent hexes are bordered by eight distinct cells.
        assert_eq!(found.len(), 8);
        assert!(land.iter().all(|c| !found.contains(c)));
    }

    #[test]
    fn anchorage_cells_exclude_cliffs_and_keep_rocks() {
        let land = cell(0, 0);
        let cliff = cell(1, 0);
        let rock = cell(-1, 0);
        let sea = map(vec![(land, island()), (cliff, Terrain::Cliff), (rock, Terrain::Rock)]);
        let found = anchorage_cells(&sea, [land]);
        assert!(!found.contains(&cliff));
        assert!(found.contains(&rock));
        assert_eq!(found.len(), 5);
    }

    #[test]
    fn anchorage_cells_exclude_cells_outside_the_map() {
        let corner = cell(3, 0);
        let found = anchorage_cells(&map(vec![(corner, island())]), [corner]);
        assert_eq!(found, BTreeSet::from([cell(3, -1), cell(2, 0), cell(2, 1)]));
    }

    #[test]
    fn anchorage_cells_are_empty_without_island_cells() {
        assert!(anchorage_cells(&map(Vec::new()), []).is_empty());
    }

    #[test]
    fn anchorage_distance_is_none_without_anchorages() {
        assert_eq!(anchorage_distance(cell(0, 0), &BTreeSet::new()), None);
    }

    #[test]
    fn anchorage_distance_is_zero_on_an_anchorage() {
        let anchorages = BTreeSet::from([cell(2, -1), cell(-3, 0)]);
        assert_eq!(anchorage_distance(cell(2, -1), &anchorages), Some(0));
    }

    #[test]
    fn anchorage_distance_picks_the_nearest_anchorage() {
        // The nearest one is neither the first nor the last of the set.
        let anchorages = BTreeSet::from([cell(-3, 0), cell(1, 1), cell(3, 0)]);
        assert_eq!(anchorage_distance(cell(0, 0), &anchorages), Some(2));
    }
}
