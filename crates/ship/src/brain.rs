//! Decision logic of the Ship: chooses one action per round to find the Treasure.

use crate::navigation::NextStep;
use crate::navigation::{anchorage_cells, next_step};
use crate::state::ShipState;
use ap_2026_common_code::geometry::{Cell, Map, Terrain};
use ap_2026_common_code::shared::IslandId;

use std::collections::BTreeSet;

/// How many extra rounds the Ship is willing to sail to avoid a rock.
//TODO: should `ROCK_COST` stay a constant, or depend on the Ship's state (e.g. remaining hull)?
const ROCK_COST: u32 = 10;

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

/// The cells of the Islands we have not visited yet.
fn unvisited_island_nearest(state: &ShipState, occupied: &BTreeSet<Cell>) -> Action {
    //the cells that are Island
    let island_cells = Cell { q: 0, r: 0 }
        .disc(state.map().radius()) //all the cells on the map
        .filter(|cell| {
            matches!(
                state.map().terrain(*cell),
                Some(Terrain::Island(id)) if !state.islands().contains_key(&id)
            )
        });

    let mut island_unvisited: Vec<Cell> = Vec::new();

    //take the only Island cells that are unvisited
    for cell in island_cells {
        if let Some(Terrain::Island(id)) = state.map().terrain(cell)
            && !state.islands().contains_key(&id)
        {
            island_unvisited.push(cell);
        }
    }

    //take the anchorage cells of the unvisited Island cells
    let anchorages = anchorage_cells(state.map(), island_unvisited);
    let mut targets: Vec<Cell> = anchorages.into_iter().collect();
    targets.sort_by_key(|cell| state.position().distance(*cell));

    //take the unvisited Island nearest
    for cell in targets {
        match next_step(
            state.map(),
            state.position(),
            cell,
            state.round(),
            state.weather_seed(),
            occupied,
            ROCK_COST,
        ) {
            NextStep::Move(to) => return Action::Move { to },
            NextStep::Hold => return Action::Hold,
            _ => (),
        }
    }

    //if there is not an Island that we don't reach, stay hold
    Action::Hold
}

/// Chooses the action for this round.
#[must_use]
pub fn decide(state: &ShipState) -> Action {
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
            ROCK_COST,
        ) {
            NextStep::Move(to) => Action::Move { to },
            NextStep::Hold => return Action::Hold,
            _ => Action::Hold,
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

/*#[cfg(test)]
mod tests {
    use super::*;
    use ap_2026_common_code::geometry::Terrain;

    /// A Ship in the centre of a small sea of clear water, knowing nothing.
    fn state() -> ShipState {
        ShipState::new()
    }

    #[test]
    fn holds_when_there_is_nothing_to_do() {
        assert_eq!(decide(&state()), Action::Hold);
    }

    #[test]
    fn declares_when_on_the_treasure() {
        //As it is, the test makes no sense
        let mut state = state();
        assert_eq!(decide(&state), Action::Declare);
    }
}*/
