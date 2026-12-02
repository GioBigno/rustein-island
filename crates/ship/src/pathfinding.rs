use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use ap_2026_common_code::geometry::{Cell, Direction};
use ap_2026_common_code::shared::{Round, Seed};
use ap_2026_common_code::wind::wind_at;

/// The six hex directions, counter-clockwise starting from east.
/// Always iterating in this order keeps tie-breaking deterministic.
const DIRECTIONS: [Direction; 6] = [
    Direction::East,
    Direction::NorthEast,
    Direction::NorthWest,
    Direction::West,
    Direction::SouthWest,
    Direction::SouthEast,
];

/// A point in space-time: "the Ship is on `cell` at the start of `round`".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct State {
    /// The cell the Ship is on.
    pub cell: Cell,
    /// The round in which the Ship is on `cell`.
    pub round: Round,
}

/// One step of a plan: either sail to a neighbouring cell, or stay put.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    /// Sail to the neighbouring cell in the given direction.
    Move(Direction),
    /// Stay on the current cell for one round.
    Hold,
}

/// Everything the planner needs to know about the world. Just data and
/// closures: no I/O, no dependency on the WG message types.
pub struct PlanEnv<'a> {
    /// The weather seed, used to compute the wind of any round.
    pub weather_seed: Seed,
    /// `true` for cells a Ship can never enter: land, or outside the
    /// archipelago. With a `Map` this is `!map.is_water(cell)`.
    pub is_blocked: &'a dyn Fn(Cell) -> bool,
    /// Extra cost of entering a cell; `0` if it is not a rock.
    pub rock_penalty: &'a dyn Fn(Cell) -> u32,
    /// `(cell, round)` pairs that another Ship will occupy. May be empty.
    pub reserved: &'a BTreeSet<(Cell, Round)>,
    /// Last round the planner may reach; nothing beyond it is explored.
    pub max_round: Round,
}

/// Admissible heuristic: the hex distance to the goal. Wind can only make a
/// path longer, never shorter, so this never overestimates the real cost.
fn heuristic(from: Cell, goal: Cell) -> u32 {
    from.distance(goal)
}

/// A* over `(cell, round)`.
///
/// Returns the actions to perform, one per round starting at
/// `start.round`. The plan is empty if `start.cell == goal`. Returns
/// `None` if the goal cannot be reached by `env.max_round`.
pub fn plan(start: State, goal: Cell, env: &PlanEnv) -> Option<Vec<Action>> {
    let mut open = BinaryHeap::new(); // Reverse((f, g, round, cell, action))
    let mut best: BTreeMap<State, u32> = BTreeMap::new();
    let mut parent: BTreeMap<State, (State, Action)> = BTreeMap::new();
    // push start; loop: pop the best; if cell == goal -> reconstruct;
    // for each neighbour, update best/parent only if g improves
    todo!()
}

/// Walks the `parent` links back from `end` to the start and returns the
/// actions in chronological order.
fn reconstruct(parent: &BTreeMap<State, (State, Action)>, end: State) -> Vec<Action> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(q: i32, r: i32) -> Cell {
        Cell { q, r }
    }

    #[test]
    fn heuristic_is_zero_at_the_goal() {
        for c in cell(0, 0).disc(3) {
            assert_eq!(heuristic(c, c), 0);
        }
    }

    #[test]
    fn heuristic_is_one_for_every_neighbour() {
        let from = cell(2, -1);
        for direction in DIRECTIONS {
            assert_eq!(heuristic(from, from.neighbour(direction)), 1);
        }
    }

    #[test]
    fn heuristic_counts_the_steps_of_a_straight_line() {
        let from = cell(-2, 3);
        for direction in DIRECTIONS {
            let mut goal = from;
            for steps in 1..=5 {
                goal = goal.neighbour(direction);
                assert_eq!(heuristic(from, goal), steps);
            }
        }
    }

    #[test]
    fn heuristic_matches_hand_computed_off_axis_distances() {
        assert_eq!(heuristic(cell(0, 0), cell(2, 1)), 3);
        assert_eq!(heuristic(cell(0, 0), cell(3, -1)), 3);
        assert_eq!(heuristic(cell(-2, -1), cell(1, 2)), 6);
        assert_eq!(heuristic(cell(4, -3), cell(-1, 1)), 5);
    }

    #[test]
    fn heuristic_is_symmetric() {
        for a in cell(0, 0).disc(3) {
            for b in cell(0, 0).disc(3) {
                assert_eq!(heuristic(a, b), heuristic(b, a));
            }
        }
    }

    #[test]
    fn heuristic_is_consistent_across_one_step() {
        let goal = cell(1, -2);
        for from in cell(0, 0).disc(4) {
            for direction in DIRECTIONS {
                let next = from.neighbour(direction);
                assert!(heuristic(from, goal) <= 1 + heuristic(next, goal));
            }
        }
    }
}
