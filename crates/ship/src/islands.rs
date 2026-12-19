//! How the Ship behaves towards Islands: when moored, whether to ask for the Clue, wait or leave.
//!
//! Nothing here talks to an Island: the Ship only sends `Action::AskClue` and later reads
//! `Event::Answered` (see `runner.rs`). This module keeps what the Islands told us ([`IslandWaits`])
//! and decides from it ([`moored_action`]).

use std::collections::BTreeMap;

use ap_2026_common_code::shared::{IslandId, Round};

/// What a Ship moored at an Island does this round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandAction {
    /// Ask the Island for its Clue.
    AskClue,
    /// Stay moored: the wait the Island asked for is not over.
    Wait,
    /// Leave the Island and sail to another one, because that is faster than waiting.
    Move,
    /// Do nothing.
    Hold,
}

/// The waits the Islands asked for with `IslandResponse::Wait(n)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IslandWaits {
    /// For each Island, the first round in which we can ask again.
    retry_at: BTreeMap<IslandId, Round>,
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
pub fn moored_action(wait_left: u32, rounds_to_other: Option<u32>) -> IslandAction {
    if wait_left == 0 {
        return IslandAction::AskClue;
    }
    match rounds_to_other {
        Some(rounds) if rounds < wait_left => IslandAction::Move,
        _ => IslandAction::Wait,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn asks_when_there_is_no_wait_left() {
        assert_eq!(moored_action(0, Some(1)), IslandAction::AskClue);
        assert_eq!(moored_action(0, None), IslandAction::AskClue);
    }

    #[test]
    fn waits_when_no_other_island_can_be_reached() {
        assert_eq!(moored_action(4, None), IslandAction::Wait);
    }

    #[test]
    fn waits_when_the_other_island_is_not_closer_than_the_wait() {
        assert_eq!(moored_action(4, Some(4)), IslandAction::Wait);
        assert_eq!(moored_action(4, Some(9)), IslandAction::Wait);
    }

    #[test]
    fn moves_when_the_other_island_is_closer_than_the_wait() {
        assert_eq!(moored_action(4, Some(3)), IslandAction::Move);
        assert_eq!(moored_action(1, Some(0)), IslandAction::Move);
    }
}
