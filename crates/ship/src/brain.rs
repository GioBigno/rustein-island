//! Decision logic of the Ship: chooses one action per round to find the Treasure.

use crate::navigation::{HORIZON, NextStep};
use crate::navigation::{anchorage_cells, next_step};
use crate::pathfinding::{Action as Step, PlanEnv, State, plan};
use crate::state::ShipState;
use ap_2026_common_code::geometry::{Cell, Map, Terrain};
use ap_2026_common_code::shared::{IslandId, Round};
use std::collections::BTreeSet;

/// The action the Ship submits in a round, chosen from its [`ShipState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Sail to a neighbouring cell.
    Move {
        /// The cell to sail to.
        to: Cell,
    },
    /// Moor at an adjacent Island.
    Moor {
        /// The Island to moor at.
        island: IslandId,
    },
    /// Ask the Island for its Clue.
    AskClue,
    /// Declare that the Treasure is on the Ship's cell.
    Declare,
    /// Do nothing this round.
    Hold,
}

/// How much the Ship wants to avoid rocks, in rounds, given its remaining hull.
fn rock_cost<M: Map>(state: &ShipState<M>) -> u32 {
    let damage = state.params().rock_damage();
    match state.hull().checked_sub(damage) {
        // The Ship survives: the more hull is left, the lower the cost.
        Some(left) if left > 0 => damage.saturating_mul(5) / left,
        // The rock would sink the Ship: avoid it as much as possible.
        _ => u32::MAX,
    }
}

/// Whether `cell` can be chosen as a destination: rocks are excluded.
fn filter_rock<M: Map>(state: &ShipState<M>, cell: Cell) -> bool {
    state.map().terrain(cell) != Some(Terrain::Rock)
}

/// Whether the Ship can move into `cell` without sinking.
fn can_pass_rock<M: Map>(state: &ShipState<M>, cell: Cell) -> bool {
    state.map().terrain(cell) != Some(Terrain::Rock) || state.hull() > state.params().rock_damage()
}

/// Sails towards the unvisited Island that can be reached in the fewest rounds.
///
/// It plans a route with `plan` to the anchorages of the Islands never visited,
/// rocks excluded, and keeps the shortest one. Between routes of the same length,
/// the anchorage closer in a straight line wins.
///
/// Returns `Move` with the first step of that route. Returns `Hold` if the route
/// starts by waiting, if that step is a rock that would sink the Ship, or if no
/// anchorage can be reached.
fn unvisited_island_nearest<M: Map>(state: &ShipState<M>, occupied: &BTreeSet<Cell>) -> Action {
    // The land cells of the Islands we have never visited.
    let island_cells = Cell { q: 0, r: 0 }
        .disc(state.map().radius()) // every cell of the map
        .filter(|cell| {
            matches!(
                state.map().terrain(*cell),
                Some(Terrain::Island(island_id)) if state.islands().get(&island_id).is_none_or(|island| !island.full_strength)
            )
        });

    // The cells next to those Islands where the Ship can go, rocks excluded.
    let mut anchorages: Vec<Cell> = anchorage_cells(state.map(), island_cells)
        .into_iter()
        .filter(|cell| filter_rock(state, *cell))
        .collect();
    // Closest first: it breaks ties and lets the search below stop early.
    anchorages.sort_by_key(|c| state.position().distance(*c));

    // Where and when every route starts.
    let plan_state = State {
        cell: state.position(),
        round: state.round(),
    };

    // Cells the Ship can never enter.
    let is_blocked = |cell: Cell| !state.map().is_water(cell) || !can_pass_rock(state, cell);

    // Extra cost of entering a cell: only rocks have one.
    let rock_penalty = |cell: Cell| {
        if state.map().terrain(cell) == Some(Terrain::Rock) {
            rock_cost(state)
        } else {
            0
        }
    };

    // Cells the other Ships occupy in the next round.
    let next_round = state.round().saturating_add(1);
    let reserved: BTreeSet<(Cell, Round)> = occupied.iter().map(|&cell| (cell, next_round)).collect();

    // What the planner needs to know about the sea.
    let plan_env = PlanEnv {
        weather_seed: state.weather_seed(),
        is_blocked: &is_blocked,
        rock_penalty: &rock_penalty,
        reserved: &reserved,
        max_round: state.round().saturating_add(HORIZON),
    };

    // The shortest route found so far, and its length in rounds.
    let mut best_path: u32 = u32::MAX;
    let mut best_moves: Vec<Step> = Vec::new();

    // Look for the anchorage with the shortest route.
    for cell in anchorages {
        // A route is at least as long as the straight-line distance, so neither
        // this cell nor the following ones can do better: skip their A* search.
        if state.position().distance(cell) >= best_path {
            break;
        }
        if let Some(moves) = plan(plan_state, cell, &plan_env)
            && let Ok(length) = u32::try_from(moves.len())
            && length < best_path
        {
            best_moves = moves;
            best_path = length;
        }
    }

    if let Some(step) = best_moves.first() {
        return match step {
            Step::Move(direction) => {
                let to = state.position().neighbour(*direction);
                if can_pass_rock(state, to) {
                    Action::Move { to }
                } else {
                    Action::Hold
                }
            }
            Step::Hold => Action::Hold,
        };
    }

    // No unvisited Island can be reached.
    Action::Hold
}

/// Chooses the action the Ship submits this round.
///
/// The first rule that applies wins:
/// 1. the Treasure is known and the Ship is on it: `Declare`;
/// 2. the Treasure is known: `Move` one step towards it;
/// 3. the Ship is moored at an Island that still owes a full-strength Clue: `AskClue`;
/// 4. the Ship is next to an Island it has not visited: `Moor`;
/// 5. otherwise `Move` along the shortest route to an unvisited Island, or `Hold`
///    if there is no move to make.
///
/// It never moves into a rock that would sink the Ship: it holds instead.
///
/// It only reads the state, so the same state always gives the same action. It
/// never looks at the turn mode, as the protocol requires.
///
/// # Panics
///
/// Panics only if a cell coordinate overflows `i32`, as `next_step`, `plan`,
/// `anchorage_cells` and the `Cell` methods it calls do. This cannot happen for
/// cells of a valid map.
#[must_use]
pub fn decide<M: Map>(state: &ShipState<M>) -> Action {
    // 1. The Treasure is known and the Ship is on it.
    if state.solved_treasure() == Some(state.position()) {
        return Action::Declare;
    }
    // 2. The Treasure is known: sail one step towards it.
    // TODO: pass the cells of the other Ships once ShipState has them.
    let occupied: BTreeSet<Cell> = BTreeSet::new();
    if let Some(target) = state.solved_treasure() {
        return match next_step(
            state.map(),
            state.position(),
            target,
            state.round(),
            state.weather_seed(),
            &occupied,
            rock_cost(state),
        ) {
            NextStep::Move(to) if can_pass_rock(state, to) => Action::Move { to },
            NextStep::Hold | NextStep::Arrived | NextStep::Unreachable | NextStep::Move(_) => Action::Hold,
        };
    }
    // 3. Moored at an Island that still owes a full-strength Clue.
    if let Some(island_id) = state.moored_at()
        && state
            .islands()
            .get(&island_id)
            .is_none_or(|island| !island.full_strength)
    {
        return Action::AskClue;
    }
    // 4. Next to an Island never visited.
    for cell in state.position().neighbours() {
        if let Some(Terrain::Island(island_id)) = state.map().terrain(cell)
            && state
                .islands()
                .get(&island_id)
                .is_none_or(|island| !island.full_strength)
        {
            return Action::Moor { island: island_id };
        }
    }
    // 5. Otherwise sail towards an unvisited Island, or hold.
    unvisited_island_nearest(state, &occupied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pathfinding::DIRECTIONS;
    use crate::state::OwnStatus;
    use ap_2026_common_code::clues::Clue;
    use ap_2026_common_code::geometry::{DefaultMap, Direction};
    use ap_2026_common_code::shared::{Params, Round, Seed, ShipId};
    use ap_2026_common_code::wind::wind_at;
    use proptest::prelude::*;
    use std::collections::BTreeMap;

    const RADIUS: u32 = 5;
    const ORIGIN: Cell = Cell { q: 0, r: 0 };
    const SEED: Seed = 42;
    const ROUND: Round = 3;

    /// A radius-`RADIUS` sea of clear water, except for the cells in `special`.
    fn sea(special: &[(Cell, Terrain)]) -> DefaultMap {
        let special: BTreeMap<Cell, Terrain> = special.iter().copied().collect();
        let cells = ORIGIN
            .disc(RADIUS)
            .map(|cell| (cell, special.get(&cell).copied().unwrap_or(Terrain::Clear)));
        DefaultMap::try_new(RADIUS, cells).expect("the disc is a complete map")
    }

    fn island(id: u8) -> Terrain {
        Terrain::Island(IslandId(id))
    }

    /// Tells the Ship where it is in round `ROUND`.
    fn place(state: &mut ShipState, position: Cell, moored_at: Option<IslandId>) {
        let status = OwnStatus {
            position,
            hull: state.params().hull_strength,
            moored_at,
        };
        state.update(ROUND, status).expect("the round is not stale");
    }

    /// A Ship at `position`, not moored, that has visited nothing.
    fn state_at(position: Cell, special: &[(Cell, Terrain)]) -> ShipState {
        let mut state =
            ShipState::new(ShipId(0), Params::default(), sea(special), SEED).expect("a valid Ship on a playable sea");
        place(&mut state, position, None);
        state
    }

    /// Leaves `cell` as the only candidate for the Treasure.
    fn solve(state: &mut ShipState, cell: Cell) {
        let clue = Clue::Within {
            centre: cell,
            radius: 0,
        };
        state.add_clue(clue).expect("the cell is a candidate");
        assert_eq!(state.solved_treasure(), Some(cell));
    }

    /// A direction that can be sailed both in `ROUND` and in the next one.
    fn fair_direction() -> Direction {
        DIRECTIONS
            .into_iter()
            .find(|d| (ROUND..=ROUND + 1).all(|r| d.relative_angle(wind_at(SEED, r)) != 3))
            .expect("at most two directions are ruled out")
    }

    #[test]
    fn declares_when_on_the_treasure() {
        let mut state = state_at(ORIGIN, &[]);
        solve(&mut state, ORIGIN);

        assert_eq!(decide(&state), Action::Declare);
    }

    #[test]
    fn sails_towards_the_known_treasure() {
        let treasure = ORIGIN.neighbour(fair_direction());
        let mut state = state_at(ORIGIN, &[]);
        solve(&mut state, treasure);

        assert_eq!(decide(&state), Action::Move { to: treasure });
    }

    #[test]
    fn known_treasure_comes_before_a_pending_clue() {
        let treasure = ORIGIN.neighbour(fair_direction());
        let mut state = state_at(ORIGIN, &[]);
        place(&mut state, ORIGIN, Some(IslandId(0)));
        solve(&mut state, treasure);

        assert_eq!(decide(&state), Action::Move { to: treasure });
    }

    #[test]
    fn asks_for_the_clue_while_moored() {
        let position = ORIGIN.neighbour(Direction::East);
        let mut state = state_at(position, &[(ORIGIN, island(0))]);
        place(&mut state, position, Some(IslandId(0)));

        assert_eq!(decide(&state), Action::AskClue);
    }

    #[test]
    fn asking_comes_before_mooring_at_another_island() {
        // The two Islands are both next to `ORIGIN`.
        let special = [
            (ORIGIN.neighbour(Direction::East), island(0)),
            (ORIGIN.neighbour(Direction::West), island(1)),
        ];
        let mut state = state_at(ORIGIN, &special);
        place(&mut state, ORIGIN, Some(IslandId(0)));
        assert_eq!(decide(&state), Action::AskClue);

        state.mark_full_strength(IslandId(0));
        assert_eq!(decide(&state), Action::Moor { island: IslandId(1) });
    }

    #[test]
    fn moors_at_an_adjacent_unvisited_island() {
        let state = state_at(ORIGIN.neighbour(Direction::East), &[(ORIGIN, island(0))]);

        assert_eq!(decide(&state), Action::Moor { island: IslandId(0) });
    }

    #[test]
    fn does_not_moor_again_at_a_visited_island() {
        let position = ORIGIN.neighbour(Direction::East);
        let mut state = state_at(position, &[(ORIGIN, island(0))]);
        place(&mut state, position, Some(IslandId(0)));
        state.mark_full_strength(IslandId(0));
        place(&mut state, position, None);

        assert_eq!(decide(&state), Action::Hold);
    }

    #[test]
    fn sails_towards_an_unvisited_island() {
        let anchorage = ORIGIN.neighbour(fair_direction());
        let state = state_at(ORIGIN, &[(anchorage.neighbour(fair_direction()), island(0))]);

        assert_eq!(decide(&state), Action::Move { to: anchorage });
    }

    #[test]
    fn sails_towards_the_nearest_unvisited_island() {
        let near_anchorage = ORIGIN.neighbour(fair_direction());
        let near = near_anchorage.neighbour(fair_direction());
        // Four steps the other way.
        let far = ORIGIN
            .ring(4)
            .max_by_key(|cell| cell.distance(near))
            .expect("the ring is not empty");
        let state = state_at(ORIGIN, &[(near, island(1)), (far, island(0))]);

        assert_eq!(decide(&state), Action::Move { to: near_anchorage });
    }

    #[test]
    fn waits_for_the_nearest_island_instead_of_switching() {
        // With this wind the best route to the nearest anchorage starts by waiting.
        let special = [(Cell { q: 0, r: -2 }, island(0)), (Cell { q: -4, r: 0 }, island(1))];
        let mut state =
            ShipState::new(ShipId(0), Params::default(), sea(&special), 0).expect("a valid Ship on a playable sea");
        let status = OwnStatus {
            position: ORIGIN,
            hull: state.params().hull_strength,
            moored_at: None,
        };
        state.update(4, status).expect("the round is not stale");

        assert_eq!(decide(&state), Action::Hold);
    }

    #[test]
    fn skips_an_island_that_cannot_be_reached() {
        // The nearest Island has water around it, but cliffs close that water off.
        let closed = Cell { q: -3, r: 0 };
        let open = Cell { q: 4, r: 0 };
        let mut special: Vec<_> = closed.ring(2).map(|cell| (cell, Terrain::Cliff)).collect();
        special.extend([(closed, island(0)), (open, island(1))]);
        let state = state_at(ORIGIN, &special);

        let action = decide(&state);

        assert!(
            matches!(action, Action::Move { to } if to.distance(open) < ORIGIN.distance(open)),
            "expected a move towards the open Island, got {action:?}"
        );
    }

    #[test]
    fn holds_when_there_is_nothing_to_do() {
        assert_eq!(decide(&state_at(ORIGIN, &[])), Action::Hold);
    }

    #[test]
    fn holds_when_no_island_has_an_anchorage() {
        let land = Cell { q: 3, r: 0 };
        let mut special: Vec<_> = land.ring(1).map(|cell| (cell, Terrain::Cliff)).collect();
        special.push((land, island(0)));

        assert_eq!(decide(&state_at(ORIGIN, &special)), Action::Hold);
    }

    #[test]
    fn holds_when_every_anchorage_is_closed_off() {
        let closed = Cell { q: -3, r: 0 };
        let mut special: Vec<_> = closed.ring(2).map(|cell| (cell, Terrain::Cliff)).collect();
        special.push((closed, island(0)));

        assert_eq!(decide(&state_at(ORIGIN, &special)), Action::Hold);
    }

    #[test]
    fn holds_when_the_treasure_cannot_be_reached() {
        let treasure = Cell { q: 2, r: 0 };
        // Two steps away, so that the Treasure cell is still not next to land.
        let special: Vec<_> = treasure.ring(2).map(|cell| (cell, Terrain::Cliff)).collect();
        let mut state = state_at(Cell { q: -3, r: 0 }, &special);
        solve(&mut state, treasure);

        assert_eq!(decide(&state), Action::Hold);
    }

    #[test]
    fn never_enters_a_rock_that_would_sink_the_ship() {
        // The Ship is surrounded by rocks, with an Island further away.
        let mut special: Vec<(Cell, Terrain)> = ORIGIN.neighbours().map(|cell| (cell, Terrain::Rock)).to_vec();
        special.push((Cell { q: 3, r: 0 }, island(0)));
        let mut state = state_at(ORIGIN, &special);
        let status = OwnStatus {
            position: ORIGIN,
            hull: 1,
            moored_at: None,
        };
        state.update(ROUND + 1, status).expect("the round is not stale");

        assert_eq!(decide(&state), Action::Hold);
    }

    #[test]
    fn does_not_choose_a_rock_as_an_anchorage() {
        // Every cell around the only Island is a rock.
        let land = Cell { q: 3, r: 0 };
        let mut special: Vec<_> = land.ring(1).map(|cell| (cell, Terrain::Rock)).collect();
        special.push((land, island(0)));

        assert_eq!(decide(&state_at(ORIGIN, &special)), Action::Hold);
    }

    fn terrain() -> impl Strategy<Value = Terrain> {
        prop_oneof![
            12 => Just(Terrain::Clear),
            2 => Just(Terrain::Rock),
            2 => Just(Terrain::Cliff),
            1 => (0..4_u8).prop_map(island),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn never_panics_and_only_moves_to_neighbouring_water(
            terrains in prop::collection::vec(terrain(), ORIGIN.disc(RADIUS).count()),
            seed in any::<Seed>(),
        ) {
            let special: Vec<_> = ORIGIN.disc(RADIUS).zip(terrains).collect();
            let map = sea(&special);
            let position = map.water_cells().next();
            let state = ShipState::new(ShipId(0), Params::default(), map, seed);
            prop_assume!(position.is_some() && state.is_ok());
            let (Some(position), Ok(mut state)) = (position, state) else {
                return Ok(());
            };
            place(&mut state, position, None);

            match decide(&state) {
                Action::Move { to } => {
                    prop_assert!(state.map().is_water(to));
                    let direction = DIRECTIONS.into_iter().find(|&d| position.neighbour(d) == to);
                    prop_assert!(direction.is_some(), "{:?} is not next to {:?}", to, position);
                    let wind = wind_at(seed, state.round());
                    prop_assert!(direction.is_some_and(|d| d.relative_angle(wind) != 3));
                }
                Action::Moor { island } => {
                    let land = Some(Terrain::Island(island));
                    prop_assert!(position.neighbours().into_iter().any(|cell| state.map().terrain(cell) == land));
                }
                Action::AskClue | Action::Declare | Action::Hold => {}
            }
        }
    }
}
