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