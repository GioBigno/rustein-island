//! Decision logic of the Ship: chooses one action per round to find the Treasure.

use ap_2026_common_code::geometry::{Cell, DefaultMap};
use ap_2026_common_code::shared::{IslandId, Params, Round, Seed};
use std::collections::{BTreeMap, BTreeSet};

/// What the Ship knows about an Island.
/// What the Ship knows about an Island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandStatus {
    /// The Ship has never moored at this Island.
    Unvisited,
    /// The Island still has a full-strength Clue to give to the Ship.
    OwesClue,
    /// The Island asked the Ship to wait until the given round.
    WaitUntil(Round),
    /// The Ship has nothing more to get from this Island.
    Done,
    /// The Island turned the Ship down.
    Refused,
}

// TODO: replace with the real ShipState (#9)
/// Temporary view of the Ship's memory.
pub struct ShipState {
    /// The cell the Ship is on.
    pub position: Cell,
    /// The current round.
    pub round: Round,
    /// The hull points the Ship has left.
    pub hull: u32,
    /// The numeric rules of this game.
    pub params: Params,
    /// The terrain of every cell.
    pub map: DefaultMap,
    /// The seed used to compute the wind of any round.
    pub weather_seed: Seed,
    /// The Treasure's cell, or `None` while it is still unknown.
    pub treasure: Option<Cell>,
    /// The Island the Ship is moored at, if any.
    pub moored_at: Option<IslandId>,
    /// The status of each Island, by identifier.
    pub islands: BTreeMap<IslandId, IslandStatus>,
    /// The cells occupied by other Ships.
    pub occupied: BTreeSet<Cell>,
}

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
    if state.treasure == Some(state.position) {
        return Action::Declare;

    //if moored at an Island that still owes a full-strength Clue
    }else if let Some(islandId)=state.moored_at  {
        if state.islands.get(&islandId).is_some(){
           return Action::AskClue;
        }
    }
    Action::Hold
}

#[cfg(test)]
mod tests {
    use super::*;
    use ap_2026_common_code::geometry::Terrain;

    /// A Ship in the centre of a small sea of clear water, knowing nothing.
    fn state() -> ShipState {
        let radius = 3;
        let centre = Cell { q: 0, r: 0 };
        let cells = centre.disc(radius).map(|cell| (cell, Terrain::Clear));
        let params = Params::default().with_archipelago_radius(radius);
        ShipState {
            position: centre,
            round: 1,
            hull: params.hull_strength,
            params,
            map: DefaultMap::try_new(radius, cells).expect("complete map"),
            weather_seed: 42,
            treasure: None,
            moored_at: None,
            islands: BTreeMap::new(),
            occupied: BTreeSet::new(),
        }
    }

    #[test]
    fn holds_when_there_is_nothing_to_do() {
        assert_eq!(decide(&state()), Action::Hold);
    }

    #[test]
    fn declares_when_on_the_treasure() {
        let mut state = state();
        state.treasure = Some(state.position);
        assert_eq!(decide(&state), Action::Declare);
    }
}
