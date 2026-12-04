//! Decision logic of the Ship: chooses one action per round to find the Treasure.

use crate::state::{ShipState};
use crate::navigation::{NextStep};
use ap_2026_common_code::geometry::{Cell, Map, Terrain};
use ap_2026_common_code::shared::{IslandId};
use crate::navigation::next_step;

use std::collections::BTreeSet;

/// How many extra rounds the Ship is willing to sail to avoid a rock.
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

/// Chooses the action for this round.
#[must_use]
pub fn decide(state: &ShipState) -> Action {
    //if Treasure cell is known and Ship is on it
    if state.solved_treasure() == Some(state.position()) {
        return Action::Declare;

    //if Treasure cell is known → Move one step toward it
    }else if state.solved_treasure().is_some(){
        // TODO: pass the cells of the other Ships once ShipState has them.
        let occupied = BTreeSet::new();
        return match next_step(state.map(),
          state.position(),
          state.solved_treasure().unwrap(),
          state.round(),
          state.weather_seed(),
          &occupied,
           ROCK_COST
        ){
            NextStep::Move(to)=>Action::Move {to},
            _=>Action::Hold
        }

    //if moored at an Island that still owes a full-strength Clue
    }else if let Some(island_id)=state.moored_at()  {
        if state.islands().get(&island_id).is_none_or(|record| !record.full_strength){
            return  Action::AskClue;
        }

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
    //to be finished
    Action::Hold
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
