//! Wind-aware pathfinding: an A* search over `(cell, round)` states. A Ship
//! never sails straight into the wind, never enters blocked cells or cells
//! booked by another Ship, and pays an extra cost for entering rocks.

use ap_2026_common_code::geometry::{Cell, Direction};
use ap_2026_common_code::shared::{Round, Seed};
use ap_2026_common_code::wind::wind_at;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// The six hex directions, counter-clockwise starting from east.
/// Always iterating in this order keeps tie-breaking deterministic.
pub(crate) const DIRECTIONS: [Direction; 6] = [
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
    ///
    /// Costs are added with saturation, so a huge penalty is safe: it just
    /// makes the cell as unattractive as possible.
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
/// `wind` is the wind of `s.round`.
///
/// # Panics
///
/// Panics if computing a neighbouring cell overflows `i32`
/// (see [`Cell::neighbour`]).
fn neighbors(s: State, wind: Direction, env: &PlanEnv) -> Vec<(Action, State, u32)> {
    // Stop if the round counter would overflow...
    let Some(next) = s.round.checked_add(1) else {
        return Vec::new();
    };

    // ...or if we would go past the last round we may plan for.
    if next > env.max_round {
        return Vec::new();
    }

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
        let cost = 1u32.saturating_add((env.rock_penalty)(cell));

        out.push((Action::Move(d), State { cell, round: next }, cost));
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
/// `None` if the goal is blocked or cannot be reached by `env.max_round`.
///
/// The plan has the lowest total cost, not necessarily the fewest rounds:
/// with rocks, a longer route around them can be cheaper.
///
/// The search is pruned in two ways that never discard the best plan: the
/// estimate of the remaining cost includes the goal's own rock penalty, and
/// states too far from the goal to reach it by `env.max_round` are skipped.
///
/// # Panics
///
/// Panics if a cell coordinate overflows `i32`.
#[must_use]
pub fn plan(start: State, goal: Cell, env: &PlanEnv) -> Option<Vec<Action>> {
    if start.cell == goal {
        return Some(Vec::new());
    }
    // A blocked goal can never be reached: don't search the whole sea for it.
    if (env.is_blocked)(goal) {
        return None;
    }

    // A Ship moves at most one cell per round, so a state farther from the
    // goal than the rounds left can never get there.
    let too_late = |state: State| state.round.saturating_add(Round::from(heuristic(state.cell, goal))) > env.max_round;
    if too_late(start) {
        return None;
    }

    // Every route to the goal pays its rock penalty on the last step, so
    // adding it to the estimate keeps the estimate admissible.
    let goal_penalty = (env.rock_penalty)(goal);
    let estimate = |cell: Cell| {
        if cell == goal {
            0
        } else {
            heuristic(cell, goal).saturating_add(goal_penalty)
        }
    };

    let mut open = BinaryHeap::new();
    let mut best: BTreeMap<State, u32> = BTreeMap::new();
    let mut parent: BTreeMap<State, (State, Action)> = BTreeMap::new();

    // `wind_at` rebuilds a whole block on each call: ask once per round.
    let mut winds: BTreeMap<Round, Direction> = BTreeMap::new();

    best.insert(start, 0);
    open.push(Reverse((estimate(start.cell), 0u32, start)));

    while let Some(Reverse((_, g, state))) = open.pop() {
        if state.cell == goal {
            return Some(reconstruct(&parent, state));
        }
        // Stale entry: we already found a cheaper way to this state.
        if g > best[&state] {
            continue;
        }
        let wind = *winds
            .entry(state.round)
            .or_insert_with(|| wind_at(env.weather_seed, state.round));
        for (action, next, cost) in neighbors(state, wind, env) {
            if too_late(next) {
                continue;
            }
            let new_g = g.saturating_add(cost);
            if best.get(&next).is_none_or(|&b| new_g < b) {
                best.insert(next, new_g);
                parent.insert(next, (state, action));
                open.push(Reverse((new_g.saturating_add(estimate(next.cell)), new_g, next)));
            }
        }
    }
    None
}

/// Walks the `parent` links back from `end` to the start and returns the
/// actions in chronological order.
fn reconstruct(parent: &BTreeMap<State, (State, Action)>, end: State) -> Vec<Action> {
    let mut actions = Vec::new();
    let mut current = end;
    while let Some(&(previous, action)) = parent.get(&current) {
        actions.push(action);
        current = previous;
    }
    actions.reverse();
    actions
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

    /// `neighbors` under the wind of the state's own round.
    fn successors(s: State, env: &PlanEnv) -> Vec<(Action, State, u32)> {
        neighbors(s, wind_at(env.weather_seed, s.round), env)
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
        assert_eq!(actions(&successors(start(), &env(&reserved))), expected);
    }

    #[test]
    fn neighbors_moves_to_the_adjacent_cell_in_the_next_round() {
        let reserved = BTreeSet::new();
        for (action, state, _) in successors(start(), &env(&reserved)) {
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
        for (action, _, cost) in successors(start(), &env) {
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
        let found = actions(&successors(start(), &env));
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
        let found = actions(&successors(start(), &env(&reserved)));
        assert!(!found.contains(&Action::Move(taken)));
        assert!(found.contains(&Action::Move(later)));
    }

    #[test]
    fn neighbors_omits_hold_when_own_cell_is_reserved() {
        let reserved = BTreeSet::from([(start().cell, ROUND + 1)]);
        let found = actions(&successors(start(), &env(&reserved)));
        assert!(!found.contains(&Action::Hold));
        assert_eq!(found.len(), 5);
    }

    #[test]
    fn neighbors_stops_after_max_round() {
        let reserved = BTreeSet::new();
        let mut env = env(&reserved);
        env.max_round = ROUND;
        assert!(successors(start(), &env).is_empty());
        env.max_round = ROUND + 1;
        assert!(!successors(start(), &env).is_empty());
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
        assert!(successors(last, &env).is_empty());
    }

    fn at(q: i32, r: i32, round: Round) -> State {
        State {
            cell: cell(q, r),
            round,
        }
    }

    /// Sails `actions` from `start()`, checking that each one is legal, and
    /// returns the final cell and the total cost.
    fn replay(actions: &[Action], env: &PlanEnv) -> (Cell, u32) {
        let mut position = start().cell;
        let mut round = start().round;
        let mut total = 0;
        for &action in actions {
            if let Action::Move(d) = action {
                let wind = wind_at(env.weather_seed, round);
                assert_ne!(d.relative_angle(wind), 3, "against the wind in round {round}");
                position = position.neighbour(d);
                assert!(!(env.is_blocked)(position), "entered {position:?}");
                total += (env.rock_penalty)(position);
            }
            total += 1;
            round += 1;
            assert!(round <= env.max_round);
            assert!(!env.reserved.contains(&(position, round)));
        }
        (position, total)
    }

    /// The lowest cost to reach `goal`, found without A*: advance one round
    /// at a time, keeping the cheapest cost of every occupied cell.
    fn cheapest_cost(goal: Cell, env: &PlanEnv) -> Option<u32> {
        let mut layer = BTreeMap::from([(start().cell, 0)]);
        let mut cheapest: Option<u32> = None;
        for round in start().round..env.max_round {
            let mut following: BTreeMap<Cell, u32> = BTreeMap::new();
            for (&from, &cost) in &layer {
                for (_, state, step) in successors(State { cell: from, round }, env) {
                    let known = following.entry(state.cell).or_insert(u32::MAX);
                    *known = (*known).min(cost + step);
                }
            }
            if let Some(&cost) = following.get(&goal) {
                cheapest = Some(cheapest.map_or(cost, |c| c.min(cost)));
            }
            layer = following;
        }
        cheapest
    }

    /// Keeps the searches small: the sea is a disc of radius 4.
    fn outside_disc(c: Cell) -> bool {
        c.distance(cell(0, 0)) > 4
    }

    #[test]
    fn reconstruct_is_empty_without_parents() {
        assert!(reconstruct(&BTreeMap::new(), start()).is_empty());
    }

    #[test]
    fn reconstruct_returns_the_actions_of_its_branch_in_order() {
        let east = Action::Move(Direction::East);
        let west = Action::Move(Direction::West);
        let parent = BTreeMap::from([
            (at(1, 0, 4), (start(), east)),
            (at(1, 0, 5), (at(1, 0, 4), Action::Hold)),
            (at(0, 0, 6), (at(1, 0, 5), west)),
            // Another branch, not leading to the requested end.
            (at(-1, 0, 4), (start(), west)),
        ]);
        assert_eq!(reconstruct(&parent, at(0, 0, 6)), vec![east, Action::Hold, west]);
    }

    #[test]
    fn plan_is_empty_when_already_on_the_goal() {
        let reserved = BTreeSet::new();
        assert_eq!(plan(start(), start().cell, &env(&reserved)), Some(Vec::new()));
    }

    #[test]
    fn plan_reaches_every_cell_at_the_lowest_cost() {
        let reserved = BTreeSet::new();
        let mut env = env(&reserved);
        env.is_blocked = &outside_disc;
        env.max_round = ROUND + 20;
        for goal in cell(0, 0).disc(3).filter(|&c| c != start().cell) {
            let actions = plan(start(), goal, &env).expect("open sea");
            let (end, cost) = replay(&actions, &env);
            assert_eq!(end, goal);
            assert_eq!(Some(cost), cheapest_cost(goal, &env), "{goal:?}");
        }
    }

    #[test]
    fn plan_does_not_sail_straight_into_the_wind() {
        let reserved = BTreeSet::new();
        let env = env(&reserved);
        let wind = wind_at(SEED, ROUND);
        let upwind = DIRECTIONS
            .into_iter()
            .find(|d| d.relative_angle(wind) == 3)
            .expect("one direction opposes the wind");
        let goal = start().cell.neighbour(upwind);
        let actions = plan(start(), goal, &env).expect("reachable");
        assert!(actions.len() > 1);
        assert_eq!(replay(&actions, &env).0, goal);
    }

    #[test]
    fn plan_goes_around_a_wall() {
        let reserved = BTreeSet::new();
        let wall = |c: Cell| outside_disc(c) || (c.q == 1 && c.r <= 1);
        let mut env = env(&reserved);
        env.is_blocked = &wall;
        env.max_round = ROUND + 30;
        let goal = cell(3, -1);
        let actions = plan(start(), goal, &env).expect("there is a way around");
        let (end, cost) = replay(&actions, &env);
        assert_eq!(end, goal);
        assert!(cost > heuristic(start().cell, goal));
        assert_eq!(Some(cost), cheapest_cost(goal, &env));
    }

    #[test]
    fn plan_rejects_a_blocked_goal() {
        let reserved = BTreeSet::new();
        let goal = cell(2, 0);
        let island = |c: Cell| c == goal;
        let mut env = env(&reserved);
        env.is_blocked = &island;
        assert_eq!(plan(start(), goal, &env), None);
    }

    #[test]
    fn plan_gives_up_on_an_enclosed_goal() {
        let reserved = BTreeSet::new();
        let goal = cell(3, 0);
        let enclosure = |c: Cell| outside_disc(c) || c.distance(goal) == 1;
        let mut env = env(&reserved);
        env.is_blocked = &enclosure;
        env.max_round = ROUND + 20;
        assert_eq!(plan(start(), goal, &env), None);
    }

    #[test]
    fn plan_respects_max_round() {
        let reserved = BTreeSet::new();
        let mut env = env(&reserved);
        let goal = cell(3, 0);
        let needed = plan(start(), goal, &env).expect("reachable").len();
        let needed = Round::try_from(needed).expect("short plan");
        env.max_round = ROUND + needed;
        assert!(plan(start(), goal, &env).is_some());
        env.max_round = ROUND + needed - 1;
        assert_eq!(plan(start(), goal, &env), None);
    }

    #[test]
    fn plan_arrives_later_when_the_goal_is_reserved() {
        let goal = start().cell.neighbour(sailable()[0]);
        let reserved = BTreeSet::from([(goal, ROUND + 1)]);
        let env = env(&reserved);
        let actions = plan(start(), goal, &env).expect("free later");
        assert!(actions.len() > 1);
        assert_eq!(replay(&actions, &env).0, goal);
    }

    #[test]
    fn plan_avoids_an_expensive_rock() {
        let reserved = BTreeSet::new();
        let goal = start().cell.neighbour(sailable()[0]).neighbour(sailable()[0]);
        let rock = start().cell.neighbour(sailable()[0]);
        let penalty = |c: Cell| if c == rock { 100 } else { 0 };
        let mut env = env(&reserved);
        env.rock_penalty = &penalty;
        let actions = plan(start(), goal, &env).expect("reachable");
        let (end, cost) = replay(&actions, &env);
        assert_eq!(end, goal);
        assert!(cost < 100, "the plan crossed the rock");
    }

    #[test]
    fn plan_crosses_a_rock_when_it_is_the_goal() {
        let reserved = BTreeSet::new();
        let goal = start().cell.neighbour(sailable()[0]);
        let penalty = |c: Cell| if c == goal { 100 } else { 0 };
        let mut env = env(&reserved);
        env.rock_penalty = &penalty;
        let actions = plan(start(), goal, &env).expect("reachable");
        assert_eq!(replay(&actions, &env), (goal, 101));
    }

    #[test]
    fn plan_is_deterministic() {
        let reserved = BTreeSet::new();
        let env = env(&reserved);
        let goal = cell(3, -2);
        assert_eq!(plan(start(), goal, &env), plan(start(), goal, &env));
    }

    #[test]
    fn plan_survives_a_huge_rock_penalty() {
        let reserved = BTreeSet::new();
        let huge = |_: Cell| u32::MAX;
        let mut env = env(&reserved);
        env.rock_penalty = &huge;
        assert!(plan(start(), cell(3, 0), &env).is_some());
    }
}
