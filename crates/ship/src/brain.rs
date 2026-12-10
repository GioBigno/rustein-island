//! Decision logic of the Ship: chooses one action per round to find the Treasure.

use crate::navigation::NextStep;
use crate::navigation::{anchorage_cells, next_step};
use crate::state::ShipState;
use ap_2026_common_code::geometry::{Cell, Map, Terrain};
use ap_2026_common_code::shared::IslandId;

use std::collections::BTreeSet;
use ap_2026_common_code::geometry::Terrain::{Clear, Island, Rock};
use crate::pathfinding::State;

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

/// Returns `cell` if it can be a destination, or `None` if it is a rock.
fn filter_rock<M: Map>(state: &ShipState<M>, cell: Cell) -> bool {
    state.map().terrain(cell) != Some(Terrain::Rock) 
}

/// Whether the Ship can move into `cell` without sinking.
fn can_pass_rock<M: Map>(state: &ShipState<M>, cell: Cell) -> bool {
    state.map().terrain(cell) != Some(Terrain::Rock) || state.hull()>state.params().rock_damage()
}

/// Sails towards the closest anchorage of an Island we have not visited yet.
///
/// Anchorages are tried from the closest one. It returns `Move` with the first
/// step of the route to the first anchorage `next_step` can reach, `Hold` if
/// that route starts by waiting, and `Hold` if no unvisited Island can be reached.
fn unvisited_island_nearest<M: Map>(state: &ShipState<M>, occupied: &BTreeSet<Cell>) -> Action {
    //the cells that are unvisited Island
    let island_cells = Cell { q: 0, r: 0 }
        .disc(state.map().radius()) //all the cells on the map
        .filter(|cell| {
            matches!(
                state.map().terrain(*cell),
                Some(Terrain::Island(id)) if !state.islands().contains_key(&id)
            )
        });

    //take the anchorage cells of the unvisited Island cells and filter their if are Rock
    let mut anchorages : Vec<Cell>= anchorage_cells(state.map(), island_cells)
        .into_iter()
        .filter(|cell| filter_rock(state, *cell))
        .collect();
    anchorages.sort_by_key(|cell| state.position().distance(*cell));

    //take the unvisited Island nearest
    for cell in anchorages {
        match next_step(
            state.map(),
            state.position(),
            cell,
            state.round(),
            state.weather_seed(),
            occupied,
            rock_cost(state),
        ) {
            NextStep::Move(to) if can_pass_rock(state, to) =>return Action::Move { to },
            NextStep::Hold => return Action::Hold,
            NextStep::Arrived | NextStep::Unreachable | NextStep::Move(_) => {}
        }
    }

    //if there is not an Island that we don't reach, stay hold
    Action::Hold
}

/// Chooses the action the Ship submits this round.
///
/// The first rule that applies wins:
/// 1. the Treasure is known and the Ship is on it: `Declare`;
/// 2. the Treasure is known: `Move` one step towards it;
/// 3. the Ship is moored at an Island that still owes a full-strength Clue: `AskClue`;
/// 4. the Ship is next to an Island it has not visited: `Moor`;
/// 5. otherwise `Move` towards the closest reachable unvisited Island, or `Hold`
///    if there is no move to make.
///
/// It only reads the state, so the same state always gives the same action. It
/// never looks at the turn mode, as the protocol requires.
///
/// # Panics
///
/// Panics only if a cell coordinate overflows `i32`, as `next_step`,
/// `anchorage_cells` and the `Cell` methods it calls do. This cannot happen for
/// cells of a valid map.
#[must_use]
pub fn decide<M: Map>(state: &ShipState<M>) -> Action {
    //if Treasure cell is known and Ship is on it
    if state.solved_treasure() == Some(state.position()) {
        return Action::Declare;
    }
    //if Treasure cell is known → Move one step toward it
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
            NextStep::Move(to)  if can_pass_rock(state, to) => Action::Move { to },
            NextStep::Hold | NextStep::Arrived | NextStep::Unreachable | NextStep::Move(_)=> Action::Hold,
        };
    }
    //if moored at an Island that still owes a full-strength Clue
    if let Some(island_id) = state.moored_at()
        && state
            .islands()
            .get(&island_id)
            .is_some_and(|record| !record.full_strength)
    {
        return Action::AskClue;
    }
    //If adjacent to an unvisited Island (and not currently moored there)
    for cell in state.position().neighbours() {
        if let Some(Terrain::Island(island)) = state.map().terrain(cell)
            && !state.islands().contains_key(&island)
        {
            return Action::Moor { island };
        }
    }
    //Otherwise → pick the closest reachable unvisited Island anchorage and Move toward it; fallback to Hold if no move is available.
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

        assert!(matches!(decide(&state), Action::Move { .. }));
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

            if let Action::Move { to } = decide(&state) {
                prop_assert_eq!(position.distance(to), 1);
                prop_assert!(state.map().is_water(to));
            }
        }
    }
}
