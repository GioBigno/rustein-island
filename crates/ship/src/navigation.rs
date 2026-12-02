//! Navigation for a Ship: turns the real map and the other Ships' positions
//! into the data the planner in [`crate::pathfinding`] understands, and
//! answers "where do I move now?".

use std::collections::BTreeSet;
use ap_2026_common_code::geometry::{Cell, Map, Terrain};
use ap_2026_common_code::shared::{Round, Seed};
use crate::pathfinding::{Action, DIRECTIONS, PlanEnv, State, plan};

/// How many rounds ahead [`next_step`] plans. A destination that needs more
/// rounds is reported as [`NextStep::Unreachable`].
pub const HORIZON: Round = 64;

/// What the Ship should do this round to get to its destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextStep {
    /// The Ship is already on the destination.
    Arrived,
    /// Sail to this neighbouring cell.
    Move(Cell),
    /// Stay put this round: the best plan starts by waiting.
    Hold,
    /// No route reaches the destination within the planning horizon, or no
    /// action is allowed this round.
    Unreachable,
}

/// Decides what the Ship does this round to get closer to `to`.
///
/// It plans the lowest-cost route to `to` and returns its first step; the
/// caller asks again every round, because the wind changes and the other
/// Ships move. The route minimises cost, not rounds: entering a rock costs
/// `rock_cost` extra, so the Ship goes around it when that is cheaper.
///
/// `rock_cost` is how much the caller wants to avoid rocks, in rounds: a
/// move costs 1, and entering a rock costs `rock_cost` more. It is not the
/// hull damage of a rock: passing the damage (for example 2) makes the Ship
/// cross a rock whenever that saves more than two rounds. With `0` rocks
/// are treated as clear water. No value forbids rocks outright, so a
/// caller whose Ship cannot survive one must check the returned cell.
///
/// `occupied` holds the cells other Ships are on; they are avoided for the
/// next round only. Land, cliffs and cells outside the map are never
/// entered, and the Ship never sails straight into the wind.
///
/// Returns [`NextStep::Arrived`] if `from == to`, [`NextStep::Hold`] if the
/// best route starts by waiting, and [`NextStep::Unreachable`] if `to`
/// cannot be reached within [`HORIZON`] rounds (for example, because it is
/// land) or if no action is allowed this round.
///
/// # Panics
///
/// Panics in the cases listed for [`plan`].
#[must_use]
pub fn next_step(
    map: &impl Map,
    from: Cell,
    to: Cell,
    current_round: Round,
    weather_seed: Seed,
    occupied: &BTreeSet<Cell>,
    rock_cost: u32,
) -> NextStep {
    if from == to {
        return NextStep::Arrived;
    }
    let Some(next_round) = current_round.checked_add(1) else {
        return NextStep::Unreachable;
    };

    // Rivals are only booked for the next round; we replan every round.
    let reserved: BTreeSet<(Cell, Round)> = occupied.iter().map(|&cell| (cell, next_round)).collect();
    let is_blocked = |cell: Cell| !map.is_water(cell);
    let rock_penalty = |cell: Cell| {
        if matches!(map.terrain(cell), Some(Terrain::Rock)) {
            rock_cost
        } else {
            0
        }
    };
    let env = PlanEnv {
        weather_seed,
        is_blocked: &is_blocked,
        rock_penalty: &rock_penalty,
        reserved: &reserved,
        max_round: current_round.saturating_add(HORIZON),
    };

    let start = State {
        cell: from,
        round: current_round,
    };
    // `from != to`, so a plan is never empty: `None` means unreachable.
    match plan(start, to, &env).and_then(|actions| actions.first().copied()) {
        Some(Action::Move(direction)) => NextStep::Move(from.neighbour(direction)),
        Some(Action::Hold) => NextStep::Hold,
        None => NextStep::Unreachable,
    }
}

/// The cells where a Ship can moor next to the land at `island_cells`.
///
/// These are the neighbours of those cells that are water, rocks included.
/// Neighbouring land, cliffs and cells outside the map are left out. The
/// result is sorted, so iteration is deterministic.
/// 
/// # Panics
///
/// Panics if a cell coordinate overflows `i32`, as [`Cell::neighbour`] does.
#[must_use]
pub fn anchorage_cells(map: &impl Map, island_cells: impl IntoIterator<Item = Cell>) -> BTreeSet<Cell> {
    island_cells
        .into_iter()
        .flat_map(|island| DIRECTIONS.map(|d| island.neighbour(d)))
        .filter(|&cell| map.is_water(cell))
        .collect()
}

/// The hex distance from `from` to the nearest of `anchorages`, or `None`
/// if there are none.
///
/// It is a lower bound on the real route length: it ignores the wind,
/// rocks and other Ships.
///
/// # Panics
///
/// Panics if a cell coordinate overflows `i32`, as [`Cell::distance`] does.
#[must_use]
pub fn anchorage_distance(from: Cell, anchorages: &BTreeSet<Cell>) -> Option<u32> {
    anchorages.iter().map(|&anchorage| from.distance(anchorage)).min()
}

#[cfg(test)]
mod tests {
    use ap_2026_common_code::geometry::Direction;
    use ap_2026_common_code::shared::IslandId;
    use ap_2026_common_code::wind::wind_at;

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

    const SEED: Seed = 42;
    const ROUND: Round = 3;

    /// `next_step` from the centre, with the usual seed, round and rock cost.
    fn step(sea: &impl Map, to: Cell, occupied: &BTreeSet<Cell>) -> NextStep {
        next_step(sea, cell(0, 0), to, ROUND, SEED, occupied, 50)
    }

    /// A direction that can be sailed both in `ROUND` and in the next one.
    fn fair_direction() -> Direction {
        DIRECTIONS
            .into_iter()
            .find(|d| (ROUND..=ROUND + 1).all(|r| d.relative_angle(wind_at(SEED, r)) != 3))
            .expect("at most two directions are ruled out")
    }

    /// A single row of clear water going east from the centre.
    struct Corridor;

    impl Map for Corridor {
        fn radius(&self) -> u32 {
            100
        }

        fn terrain(&self, cell: Cell) -> Option<Terrain> {
            if !self.contains(cell) {
                return None;
            }
            let water = cell.r == 0 && cell.q >= 0;
            Some(if water { Terrain::Clear } else { Terrain::Cliff })
        }
    }

    #[test]
    fn next_step_has_arrived_on_the_destination() {
        let found = step(&map(Vec::new()), cell(0, 0), &BTreeSet::new());
        assert_eq!(found, NextStep::Arrived);
    }

    #[test]
    fn next_step_moves_onto_an_adjacent_destination() {
        let to = cell(0, 0).neighbour(fair_direction());
        let found = step(&map(Vec::new()), to, &BTreeSet::new());
        assert_eq!(found, NextStep::Move(to));
    }

    #[test]
    fn next_step_never_sails_straight_into_the_wind() {
        let wind = wind_at(SEED, ROUND);
        let upwind = DIRECTIONS
            .into_iter()
            .find(|d| d.relative_angle(wind) == 3)
            .expect("one direction opposes the wind");
        let to = cell(0, 0).neighbour(upwind);
        let found = step(&map(Vec::new()), to, &BTreeSet::new());
        assert_ne!(found, NextStep::Move(to));
        assert_ne!(found, NextStep::Unreachable);
    }

    #[test]
    fn next_step_does_not_enter_an_occupied_cell() {
        let to = cell(0, 0).neighbour(fair_direction());
        let found = step(&map(Vec::new()), to, &BTreeSet::from([to]));
        assert_ne!(found, NextStep::Move(to));
        assert_ne!(found, NextStep::Unreachable);
    }

    #[test]
    fn next_step_holds_when_every_neighbour_is_occupied() {
        let occupied = BTreeSet::from(cell(0, 0).neighbours());
        let found = step(&map(Vec::new()), cell(2, 0), &occupied);
        assert_eq!(found, NextStep::Hold);
    }

    #[test]
    fn next_step_is_unreachable_when_no_action_is_free() {
        let mut occupied = BTreeSet::from(cell(0, 0).neighbours());
        occupied.insert(cell(0, 0));
        let found = step(&map(Vec::new()), cell(2, 0), &occupied);
        assert_eq!(found, NextStep::Unreachable);
    }

    #[test]
    fn next_step_cannot_reach_land_or_cells_outside_the_map() {
        let land = cell(2, 0);
        let sea = map(vec![(land, island())]);
        for to in [land, cell(4, 0)] {
            assert_eq!(step(&sea, to, &BTreeSet::new()), NextStep::Unreachable);
        }
    }

    #[test]
    fn next_step_avoids_a_rock_only_when_it_has_a_cost() {
        let rock = cell(0, 0).neighbour(fair_direction());
        let to = rock.neighbour(fair_direction());
        let sea = map(vec![(rock, Terrain::Rock)]);
        let decide = |rock_cost| next_step(&sea, cell(0, 0), to, ROUND, SEED, &BTreeSet::new(), rock_cost);
        assert_eq!(decide(0), NextStep::Move(rock));
        assert_ne!(decide(50), NextStep::Move(rock));
        assert_ne!(decide(50), NextStep::Unreachable);
    }

    #[test]
    fn next_step_enters_a_rock_that_is_the_destination() {
        let to = cell(0, 0).neighbour(fair_direction());
        let sea = map(vec![(to, Terrain::Rock)]);
        assert_eq!(step(&sea, to, &BTreeSet::new()), NextStep::Move(to));
    }

    #[test]
    fn next_step_gives_up_beyond_the_horizon() {
        let too_far = i32::try_from(HORIZON).expect("small horizon") + 1;
        let found = step(&Corridor, cell(too_far, 0), &BTreeSet::new());
        assert_eq!(found, NextStep::Unreachable);
    }

    #[test]
    fn next_step_is_unreachable_in_the_last_round() {
        let found = next_step(
            &map(Vec::new()),
            cell(0, 0),
            cell(1, 0),
            Round::MAX,
            SEED,
            &BTreeSet::new(),
            50,
        );
        assert_eq!(found, NextStep::Unreachable);
    }

    /// Asks `next_step` round after round until the Ship arrives, checking
    /// every move, and returns the cells entered.
    fn sail(sea: &impl Map, to: Cell) -> Vec<Cell> {
        let mut position = cell(0, 0);
        let mut entered = Vec::new();
        for round in ROUND..ROUND + HORIZON {
            match next_step(sea, position, to, round, SEED, &BTreeSet::new(), 50) {
                NextStep::Arrived => return entered,
                NextStep::Hold => {}
                NextStep::Move(next) => {
                    let direction = DIRECTIONS
                        .into_iter()
                        .find(|&d| position.neighbour(d) == next)
                        .expect("moves to a neighbour");
                    assert_ne!(direction.relative_angle(wind_at(SEED, round)), 3);
                    assert!(sea.is_water(next), "entered {next:?}");
                    position = next;
                    entered.push(next);
                }
                NextStep::Unreachable => panic!("unreachable from {position:?}"),
            }
        }
        panic!("did not arrive within the horizon");
    }

    #[test]
    fn next_step_sails_a_straight_route_of_several_steps() {
        // A direction that the wind does not oppose in any of the three rounds.
        let direction = DIRECTIONS
            .into_iter()
            .find(|d| (ROUND..ROUND + 3).all(|r| d.relative_angle(wind_at(SEED, r)) != 3))
            .expect("three rounds rule out at most three directions");
        let first = cell(0, 0).neighbour(direction);
        let second = first.neighbour(direction);
        let third = second.neighbour(direction);
        assert_eq!(sail(&map(Vec::new()), third), vec![first, second, third]);
    }

    #[test]
    fn next_step_goes_around_islands_and_cliffs() {
        let to = cell(2, 0);
        let sea = map(vec![
            (cell(1, 0), island()),
            (cell(1, -1), Terrain::Cliff),
            (cell(2, -1), Terrain::Cliff),
        ]);
        let entered = sail(&sea, to);
        assert_eq!(entered.last(), Some(&to));
        // Longer than the straight line, which is blocked.
        assert!(entered.len() > 2);
    }
}
