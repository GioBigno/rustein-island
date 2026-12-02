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

/// Successors of a state as `(action, new state, cost)`, in a fixed order.
fn neighbors(s: State, env: &PlanEnv) -> Vec<(Action, State, u32)> {
    // Stop if the round counter would overflow...
    let Some(next) = s.round.checked_add(1) else {
        return Vec::new();
    };

    // ...or if we would go past the last round we may plan for.
    if next > env.max_round {
        return Vec::new();
    }

    // The wind is the same for every move we try from this round.
    let wind = wind_at(env.weather_seed, s.round);
    // At most 6 moves plus Hold, so allocate once.
    let mut out = Vec::with_capacity(7);

    for d in DIRECTIONS {
        // Angle 3 means sailing straight into the wind: not allowed.
        if d.relative_angle(wind) == 3 {
            continue;
        }
        let cell = s.cell.neighbour(d);

        // Skip land, and cells another Ship has booked for next round.
        if (env.is_blocked)(cell) || env.reserved.contains(&(cell, next)) {
            continue;
        }
        // Base cost of 1 per move, plus the rock penalty if any.
        let cost = 1 + (env.rock_penalty)(cell);

        out.push((
            Action::Move(d),
            State {
                cell: s.cell,
                round: next,
            },
            1,
        ));
    }

    // Staying put is always possible, unless our own cell is reserved.
    if !env.reserved.contains(&(s.cell, next)) {
        out.push((
            Action::Hold,
            State {
                cell: s.cell,
                round: next,
            },
            1,
        ));
    }

    out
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

    const SEED: Seed = 42;
    const ROUND: Round = 3;

    fn open_sea(_: Cell) -> bool {
        false
    }

    fn no_rocks(_: Cell) -> u32 {
        0
    }

    fn env(reserved: &BTreeSet<(Cell, Round)>) -> PlanEnv<'_> {
        PlanEnv {
            weather_seed: SEED,
            is_blocked: &open_sea,
            rock_penalty: &no_rocks,
            reserved,
            max_round: 100,
        }
    }

    fn start() -> State {
        State {
            cell: cell(0, 0),
            round: ROUND,
        }
    }

    /// The directions not pointing straight into the wind of `ROUND`.
    fn sailable() -> Vec<Direction> {
        let wind = wind_at(SEED, ROUND);
        DIRECTIONS.into_iter().filter(|d| d.relative_angle(wind) != 3).collect()
    }

    fn actions(successors: &[(Action, State, u32)]) -> Vec<Action> {
        successors.iter().map(|&(action, _, _)| action).collect()
    }

    #[test]
    fn neighbors_lists_sailable_moves_in_order_then_hold() {
        let reserved = BTreeSet::new();
        let mut expected: Vec<Action> = sailable().into_iter().map(Action::Move).collect();
        expected.push(Action::Hold);
        assert_eq!(expected.len(), 6);
        assert_eq!(actions(&neighbors(start(), &env(&reserved))), expected);
    }

    #[test]
    fn neighbors_moves_to_the_adjacent_cell_in_the_next_round() {
        let reserved = BTreeSet::new();
        for (action, state, _) in neighbors(start(), &env(&reserved)) {
            let expected = match action {
                Action::Move(d) => start().cell.neighbour(d),
                Action::Hold => start().cell,
            };
            assert_eq!(state.cell, expected, "{action:?}");
            assert_eq!(state.round, ROUND + 1);
        }
    }

    #[test]
    fn neighbors_adds_the_rock_penalty_to_moves_only() {
        let reserved = BTreeSet::new();
        let rocks = |_: Cell| 4;
        let mut env = env(&reserved);
        env.rock_penalty = &rocks;
        for (action, _, cost) in neighbors(start(), &env) {
            let expected = match action {
                Action::Move(_) => 5,
                Action::Hold => 1,
            };
            assert_eq!(cost, expected, "{action:?}");
        }
    }

    #[test]
    fn neighbors_skips_blocked_cells() {
        let reserved = BTreeSet::new();
        let blocked_direction = sailable()[0];
        let blocked = |c: Cell| c == start().cell.neighbour(blocked_direction);
        let mut env = env(&reserved);
        env.is_blocked = &blocked;
        let found = actions(&neighbors(start(), &env));
        assert!(!found.contains(&Action::Move(blocked_direction)));
        assert_eq!(found.len(), 5);
    }

    #[test]
    fn neighbors_skips_cells_reserved_for_the_next_round_only() {
        let taken = sailable()[0];
        let later = sailable()[1];
        let reserved = BTreeSet::from([
            (start().cell.neighbour(taken), ROUND + 1),
            (start().cell.neighbour(later), ROUND + 2),
        ]);
        let found = actions(&neighbors(start(), &env(&reserved)));
        assert!(!found.contains(&Action::Move(taken)));
        assert!(found.contains(&Action::Move(later)));
    }

    #[test]
    fn neighbors_omits_hold_when_own_cell_is_reserved() {
        let reserved = BTreeSet::from([(start().cell, ROUND + 1)]);
        let found = actions(&neighbors(start(), &env(&reserved)));
        assert!(!found.contains(&Action::Hold));
        assert_eq!(found.len(), 5);
    }

    #[test]
    fn neighbors_stops_after_max_round() {
        let reserved = BTreeSet::new();
        let mut env = env(&reserved);
        env.max_round = ROUND;
        assert!(neighbors(start(), &env).is_empty());
        env.max_round = ROUND + 1;
        assert!(!neighbors(start(), &env).is_empty());
    }

    #[test]
    fn neighbors_is_empty_when_the_round_would_overflow() {
        let reserved = BTreeSet::new();
        let mut env = env(&reserved);
        env.max_round = Round::MAX;
        let last = State {
            cell: cell(0, 0),
            round: Round::MAX,
        };
        assert!(neighbors(last, &env).is_empty());
    }
}
