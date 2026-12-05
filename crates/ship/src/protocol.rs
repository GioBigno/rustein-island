//! Message types exchanged between the Admiralty and a Ship.
//!
//! **Temporary.** Copied from the WG protocol until `Common_Code` publishes
//! `messages` and `views`; then replace this module with those crates.

use std::collections::{BTreeMap, BTreeSet};

use ap_2026_common_code::clues::Clue;
use ap_2026_common_code::geometry::{Cell, DefaultMap};
use ap_2026_common_code::islandtrait::island::IslandResponse;
use ap_2026_common_code::shared::{IslandId, Params, Round, Seed, ShipId, TurnToken};

/// Everything a Ship is told before round one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Welcome {
    /// The ID of the receiving Ship.
    pub ship: ShipId,
    /// Every Ship playing this game.
    pub roster: Vec<ShipId>,
    /// Every numeric rule of this game.
    pub params: Params,
    /// The terrain of every cell.
    pub map: DefaultMap,
    /// Seeds the wind.
    pub weather_seed: Seed,
}

/// State of this Ship after a round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShipStatus {
    /// The Ship is still playing.
    Afloat {
        /// Current cell.
        position: Cell,
        /// Remaining hull; reaching zero sinks the Ship.
        hull: u32,
        /// Whether the Ship is moored at an Island.
        moored: bool,
        /// Current ally (if any).
        ally: Option<ShipId>,
        /// Clues this Ship holds.
        owned_clues: BTreeSet<Clue>,
    },
    /// The Ship has sunk.
    Sunk {
        /// The round in which the Ship sank.
        sunk_round: Round,
        /// Full-strength Clues held when it sank.
        full_strength_clues_at_sinking: usize,
    },
}

/// What a single Ship sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShipView {
    /// Ships in sight of this Ship or of its ally, with their cells.
    pub view: Vec<(ShipId, Cell)>,
    /// State of this Ship.
    pub ship_status: ShipStatus,
}

/// The single action a Ship plays in a round.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Sail to a neighbouring cell.
    Move {
        /// Destination cell.
        to: Cell,
    },
    /// Moor at an adjacent Island.
    Moor {
        /// The Island to moor at.
        island: IslandId,
    },
    /// Ask the Island the Ship is moored at for its Clue.
    AskClue,
    /// Fire at another Ship.
    Bombard {
        /// The Ship fired at.
        target: ShipId,
    },
    /// Propose an alliance.
    ProposeAlliance {
        /// The Ship receiving the proposal.
        to: ShipId,
    },
    /// Accept a pending alliance proposal.
    AcceptAlliance {
        /// The Ship that proposed.
        proposer: ShipId,
    },
    /// Leave the current alliance.
    BreakAlliance,
    /// Declare that the Treasure is on the Ship's cell.
    Declare,
    /// Do nothing this round.
    Hold,
}

/// Something that happened during a round and that this Ship is told about.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// `by` fired at `target`.
    Fired {
        /// The firing Ship.
        by: ShipId,
        /// The Ship fired at.
        target: ShipId,
    },
    /// A shot hit `target`.
    Hit {
        /// The Ship hit.
        target: ShipId,
        /// Hull left after the hit.
        hull_left: u32,
    },
    /// A shot missed `target`.
    Missed {
        /// The Ship missed.
        target: ShipId,
    },
    /// `ship` struck a rock.
    StruckRock {
        /// The Ship that struck the rock.
        ship: ShipId,
    },
    /// `ship` sank.
    Sunk {
        /// The Ship that sank.
        ship: ShipId,
        /// Who sank it; `None` for a rock (in that case nobody inherits its Clues).
        by: Option<ShipId>,
    },
    /// This Ship inherited the Clues of a Ship it sank.
    Inherited {
        /// The sunk Ship.
        from: ShipId,
        /// The inherited Clues.
        clues: BTreeSet<Clue>,
    },
    /// This Ship moored at `island`.
    Moored {
        /// The Island moored at.
        island: IslandId,
    },
    /// `island` repaired this Ship.
    Repaired {
        /// The repairing Island.
        island: IslandId,
        /// Hull after the repair.
        hull: u32,
    },
    /// Who visited `island` and when.
    Visitors {
        /// The Island.
        island: IslandId,
        /// The rounds in which each Ship visited.
        visits: BTreeMap<ShipId, Vec<Round>>,
    },
    /// `island` answered an `AskClue`.
    Answered {
        /// The answering Island.
        island: IslandId,
        /// The answer.
        answer: IslandResponse,
    },
    /// An alliance was formed.
    AllianceFormed {
        /// The proposing Ship.
        proposer: ShipId,
        /// The accepting Ship.
        accepter: ShipId,
    },
    /// An alliance was broken with `BreakAlliance`.
    AllianceBroken {
        /// The Ship that broke it.
        by: ShipId,
        /// The former ally.
        with: ShipId,
    },
    /// `ship` declared `cell`.
    Declared {
        /// The declaring Ship.
        ship: ShipId,
        /// The declared cell.
        cell: Cell,
    },
}

/// A letter a Ship sends to another Ship. Its content is unchecked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    /// The recipient.
    pub to: ShipId,
    /// Clues the sender claims are true.
    pub clues: Vec<Clue>,
    /// Free text.
    pub text: String,
}

/// A letter delivered to this Ship. Written by a rival.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivered {
    /// The round in which the letter was sent.
    pub round: Round,
    /// The sender (it cannot be forged).
    pub from: ShipId,
    /// Clues the sender claims are true.
    pub clues: Vec<Clue>,
    /// Free text.
    pub text: String,
}

/// Why the Admiralty refused a submission.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Rejection {
    WrongRound { open: Round },
    StaleToken,
    NotANeighbour,
    OutsideArchipelago,
    CellIsLand,
    CellOccupied { by: ShipId },
    AgainstTheWind,
    NotAdjacentToIsland,
    NoBerth,
    IslandRefused,
    NotMoored,
    OutOfRange,
    NotVisible,
    NoSuchShip,
    AlreadyAllied,
    NoSuchProposal,
    NotAllied,
    TargetHasSunk,
    TooMuchMail,
}

/// Why the game ended for this Ship.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// This Ship sank.
    Sunk,
    /// Somebody declared the Treasure correctly.
    Declared,
    /// The round limit was reached.
    RoundCap,
}

/// What a Ship is told about the result of the game.
///
/// Placeholder: the runner never inspects it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome;

/// A message from the Admiralty to a Ship.
#[derive(Debug, PartialEq, Eq)]
pub enum AdmiraltyToShip {
    /// Always the first message.
    Welcome(Welcome),
    /// The round is open; answer before the deadline.
    RoundOpen {
        /// The round being opened.
        round: Round,
        /// Milliseconds from receipt of the message.
        deadline_ms: u32,
        /// What this Ship sees.
        view: ShipView,
        /// Must be returned unchanged in the `Submit` for this round.
        token: TurnToken,
    },
    /// The round has been resolved.
    RoundResult {
        /// The resolved round.
        round: Round,
        /// What this Ship sees after the round.
        view: ShipView,
        /// What this Ship is told happened.
        events: Vec<Event>,
        /// Letters from other Ships.
        inbox: Vec<Delivered>,
    },
    /// The submission for `round` was refused and counts as `Hold`.
    Rejected {
        /// The round of the refused submission.
        round: Round,
        /// Why it was refused.
        reason: Rejection,
    },
    /// The last message a Ship ever receives.
    GameOver {
        /// The round in which the game ended for this Ship.
        round: Round,
        /// Why it ended.
        reason: EndReason,
        /// What this Ship is told about the result.
        outcome: Option<Outcome>,
    },
}

/// A message from a Ship to the Admiralty.
#[derive(Debug, PartialEq, Eq)]
pub enum ShipToAdmiralty {
    /// Exactly one action for the open round, plus any letters.
    Submit {
        /// The round this submission answers.
        round: Round,
        /// The token received in the matching `RoundOpen`.
        token: TurnToken,
        /// The chosen action.
        action: Action,
        /// Letters to other Ships.
        outbox: Vec<Letter>,
    },
}
