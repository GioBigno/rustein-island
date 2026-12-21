//! How the Ship behaves towards Islands: when moored, whether to ask for the Clue, wait or leave.
//!
//! Nothing here talks to an Island: the Ship only sends `Action::AskClue` and later reads
//! `Event::Answered` (see `runner.rs`). This module keeps what the Islands told us ([`IslandWaits`])
//! and decides from it ([`moored_action`]).

use ap_2026_common_code::clues::Clue;
use ap_2026_common_code::islandtrait::island::{IslandResponse, MoorResponse};
use ap_2026_common_code::shared::{IslandId, Round};
use std::collections::BTreeMap;
use std::fmt::Debug;

/// What a Ship moored at an Island does this round.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IslandAction {
    ///Take the Clue to give by Island
    TakeClue(Clue),
    /// Ask the Island for its Clue.
    AskClue,
    /// Stay moored: the wait the Island asked for is not over.
    Wait,
    /// Leave the Island and sail to another one, because that is faster than waiting.
    Move,
}

///What a Ship do when receives an Island answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoorAction {
    /// Island gives the ok to the Moor action
    Moor,
    ///Ship is waiting for an available berth.
    Wait,
    ///Ship was rejects and it has to go away
    Move,
}

/// The waits the Islands asked for with `IslandResponse::Wait(n)`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct IslandWaits {
    /// For each Island, the first round in which we can ask again.
    retry_at: BTreeMap<IslandId, Round>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitNoBerth {
    how_wait: u32,
}

///Default the Ship wait for 5 Rounds before goes away
impl Default for WaitNoBerth {
    fn default() -> Self {
        WaitNoBerth { how_wait: 5 }
    }
}

impl WaitNoBerth {
    fn new(wait: u32) -> WaitNoBerth {
        WaitNoBerth { how_wait: wait }
    }
}

impl IslandWaits {
    /// No Island has asked us to wait.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records that `island` answered `Wait(rounds)` to the `AskClue` of round `round`: we can ask
    /// again from round `round + rounds`. A newer answer replaces the older one.
    pub fn note_wait(&mut self, island: IslandId, round: Round, rounds: u32) {
        self.retry_at.insert(island, round.saturating_add(rounds));
    }

    /// Forgets the wait of `island`, for when it gave us a Clue or has nothing more to give.
    pub fn clear(&mut self, island: IslandId) {
        self.retry_at.remove(&island);
    }

    /// The rounds still to wait before asking `island` again, seen from round `round`.
    /// It is `0` if the Island asked for no wait or the wait is over.
    #[must_use]
    pub fn wait_left(&self, island: IslandId, round: Round) -> u32 {
        self.retry_at
            .get(&island)
            .map_or(0, |retry_at| retry_at.saturating_sub(round))
    }
}

/// Decides what a Ship moored at an Island does, given the wait left and the trip to another Island.
///
/// `wait_left` is the rounds left before the Island can be asked again, see
/// [`IslandWaits::wait_left`]. `rounds_to_other` is the rounds the shortest route to another
/// Island takes, or `None` if there is none.
///
/// - no wait left: [`IslandAction::AskClue`];
/// - another Island is reached in strictly fewer rounds than the wait left: [`IslandAction::Move`].
///   Leaving resets the wait (protocol §7), so a tie is not worth it;
/// - otherwise [`IslandAction::Wait`].
#[must_use]
pub fn moored_action(wait: &mut IslandWaits, island: IslandId, round: Round, response: IslandResponse) -> IslandAction {
    match response {
        IslandResponse::Respond(clue) => {
            wait.clear(island);
            IslandAction::TakeClue(clue)
        }
        IslandResponse::Wait(rounds) => {
            if !wait.retry_at.contains_key(&island) {
                wait.note_wait(island, round, rounds);
            }

            if wait.wait_left(island, round) == 0 {
                wait.clear(island);
                IslandAction::AskClue
            } else {
                IslandAction::Wait
            }
        }
        _ => {
            wait.clear(island);
            IslandAction::Move
        }
    }
}

///Decides what a Ship does based on the response of Island MoorAction
/// If the MoorResponse is Moor the Ship moor on the Island,
/// otherwise it waits until another Ship moves away from the Island
/// or she moves away from Island if he rejects her
#[must_use]
pub fn ask_to_moor(answer: MoorResponse, wait: &mut WaitNoBerth) -> MoorAction {
    match answer {
        MoorResponse::Accepted => MoorAction::Moor,
        MoorResponse::NoBerth => {
            if wait.how_wait > 0 {
                wait.how_wait -= 1;
                MoorAction::Wait
            } else {
                MoorAction::Move
            }
        }
        _ => MoorAction::Move,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ap_2026_common_code::geometry::Cell;

    const ISLAND: IslandId = IslandId(0);
    const OTHER: IslandId = IslandId(1);

    #[test]
    fn no_wait_asked_means_no_wait_left() {
        assert_eq!(IslandWaits::new().wait_left(ISLAND, 5), 0);
    }

    #[test]
    fn the_wait_counts_down_with_the_rounds() {
        let mut waits = IslandWaits::new();
        waits.note_wait(ISLAND, 5, 3);

        assert_eq!(waits.wait_left(ISLAND, 5), 3);
        assert_eq!(waits.wait_left(ISLAND, 7), 1);
        assert_eq!(waits.wait_left(ISLAND, 8), 0);
        assert_eq!(waits.wait_left(ISLAND, 20), 0);
    }

    #[test]
    fn waits_are_kept_per_island() {
        let mut waits = IslandWaits::new();
        waits.note_wait(ISLAND, 5, 3);

        assert_eq!(waits.wait_left(OTHER, 5), 0);
    }

    #[test]
    fn a_newer_answer_replaces_the_older_one() {
        let mut waits = IslandWaits::new();
        waits.note_wait(ISLAND, 5, 3);
        waits.note_wait(ISLAND, 6, 1);

        assert_eq!(waits.wait_left(ISLAND, 6), 1);
    }

    #[test]
    fn clear_forgets_the_wait() {
        let mut waits = IslandWaits::new();
        waits.note_wait(ISLAND, 5, 3);
        waits.clear(ISLAND);

        assert_eq!(waits.wait_left(ISLAND, 5), 0);
    }

    #[test]
    fn a_huge_wait_does_not_overflow() {
        let mut waits = IslandWaits::new();
        waits.note_wait(ISLAND, Round::MAX, u32::MAX);

        assert_eq!(waits.wait_left(ISLAND, Round::MAX), 0);
    }

    #[test]
    fn try_to_moor_an_island() {
        let mut wait = WaitNoBerth::default();

        assert_eq!(ask_to_moor(MoorResponse::Refused, &mut wait), MoorAction::Move);
        assert_eq!(ask_to_moor(MoorResponse::NoBerth, &mut wait), MoorAction::Wait);
        assert_eq!(wait.how_wait, 4);
        assert_eq!(ask_to_moor(MoorResponse::NoBerth, &mut wait), MoorAction::Wait);
        assert_eq!(wait.how_wait, 3);

        wait.how_wait = 0;
        assert_eq!(ask_to_moor(MoorResponse::NoBerth, &mut wait), MoorAction::Move);
        assert_eq!(ask_to_moor(MoorResponse::Accepted, &mut wait), MoorAction::Moor);
    }
    #[test]
    fn take_clue_from_island() {
        let clue = Clue::Within {
            centre: Cell { q: 10, r: 5 },
            radius: 5,
        };
        let mut wait = IslandWaits::new();
        assert!(moored_action(&mut wait, ISLAND, 5, IslandResponse::Respond(clue)) == IslandAction::TakeClue(clue));
        assert!(moored_action(&mut wait, ISLAND, 5, IslandResponse::Wait(6)) == IslandAction::Wait);
        assert_eq!(wait.retry_at.contains_key(&ISLAND), true);
        assert!(moored_action(&mut wait, ISLAND, 5, IslandResponse::Wait(6)) == IslandAction::Wait);
        assert!(moored_action(&mut wait, ISLAND, 10, IslandResponse::Wait(6)) == IslandAction::Wait);
        assert!(moored_action(&mut wait, ISLAND, 11, IslandResponse::Wait(6)) == IslandAction::AskClue);
        assert!(moored_action(&mut wait, ISLAND, 11, IslandResponse::Refused) == IslandAction::Move);
        assert!(moored_action(&mut wait, ISLAND, 11, IslandResponse::NothingMore) == IslandAction::Move);
    }
}
