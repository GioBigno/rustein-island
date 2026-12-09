//! The Ship's thread: talks to the Admiralty over its two channel endpoints.
//!
//! The runner translates each message into calls on [`ShipState`], on every `RoundOpen` the Ship
//! picks an [`Action`] and sends it back. The code is the same in both turn modes.

use std::time::{Duration, Instant};

use ap_2026_common_code::islandtrait::island::IslandResponse;
use ap_2026_common_code::shared::{IslandId, Round, TurnToken};
use crossbeam_channel::{Receiver, Sender};
use log::{debug, info, warn};

use crate::protocol::{
    Action, AdmiraltyToShip, Delivered, EndReason, Event, ShipStatus, ShipToAdmiralty, ShipView, Welcome,
};
use crate::{OwnStatus, ShipState};

/// Log taget used before `Welcome` tells the Ship its id.
const PRE_WELCOME_LOG_TARGET: &str = "ship";

/// How the game ended for this Ship.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipExit {
    /// The Admiralty sent `GameOver`.
    GameOver(EndReason),
    /// One of the two channel endpoints was closed.
    ChannelClosed,
    /// `Welcome` described a game the Ship can't play, (e.g. an id with no corner).
    InvalidWelcome,
}

/// Runs a Ship until it sinks or the game is over.
///
/// Messages that arrive before `Welcome` are logged and ignored. After that, every `RoundOpen`
/// gets exactly one `Submit` with that `RoundOpen`'s round and token. Letters from other Ships
/// are counted and thrown away. Every message sent or received is logged with target `ship::<id>`.
///
/// Returns when `GameOver` arrives, when either endpoint is disconnected, or when `Welcome`
/// can't initialise the state. It never sends anything after `GameOver`.
///
/// # Panics
///
/// Might panic only if the map in `Welcome` breaks the contract of `Map::radius`, as
/// [`ShipState::new`] does.
pub fn run_ship(rx: Receiver<AdmiraltyToShip>, tx: Sender<ShipToAdmiralty>) -> ShipExit {
    let exit = match wait_for_welcome(&rx) {
        Ok(welcome) => match Ship::new(welcome) {
            Some(mut ship) => ship.play(&rx, &tx),
            None => ShipExit::InvalidWelcome,
        },
        Err(exit) => exit,
    };
    // The protocol asks a Ship that is out to drop its endpoints and return.
    drop(tx);
    drop(rx);
    exit
}

/// Waits for `Welcome`, logging and ignoring anything else.
fn wait_for_welcome(rx: &Receiver<AdmiraltyToShip>) -> Result<Welcome, ShipExit> {
    loop {
        let Ok(message) = rx.recv() else {
            info!(target: PRE_WELCOME_LOG_TARGET, "channel disconnected before Welcome");
            return Err(ShipExit::ChannelClosed);
        };
        debug!(target: PRE_WELCOME_LOG_TARGET, "received {}", summary(&message));
        match message {
            AdmiraltyToShip::Welcome(welcome) => return Ok(welcome),
            other => warn!(target: PRE_WELCOME_LOG_TARGET, "ignored before Welcome: {}", summary(&other)),
        }
    }
}

/// Placeholder for `brain::decide`.
fn decide(_state: &ShipState) -> Action {
    Action::Hold
}

/// The time we allow ourselves to decide: 80% of the deadline, so the answer leaves in time.
fn time_budget(deadline_ms: u32) -> Duration {
    Duration::from_millis(u64::from(deadline_ms) * 4 / 5)
}

/// A short description of a message for the logs.
fn summary(message: &AdmiraltyToShip) -> String {
    match message {
        // Say who the Welcome is for.
        AdmiraltyToShip::Welcome(welcome) => format!("Welcome for {:?}", welcome.ship),
        // Say how many letters arrived.
        AdmiraltyToShip::RoundResult {
            round, events, inbox, ..
        } => format!(
            "RoundResult {{ round: {round}, events: {events:?}, inbox: {} letters }}",
            inbox.len()
        ),
        other => format!("{other:?}"),
    }
}

/// A Ship that has received `Welcome`.
struct Ship {
    /// What the Ship knows.
    state: ShipState,
    /// Log target, `ship::<id>`.
    target: String,
    /// The Island we are moored at.
    moored_at: Option<IslandId>,
}

impl Ship {
    /// Builds the state from `Welcome`, or logs why it can't.
    fn new(welcome: Welcome) -> Option<Self> {
        let target = format!("ship::{}", welcome.ship.0);
        match ShipState::new(welcome.ship, welcome.params, welcome.map, welcome.weather_seed) {
            Ok(state) => Some(Self {
                state,
                target,
                moored_at: None,
            }),
            Err(error) => {
                warn!(target: &target, "can't play this game: {error}");
                None
            }
        }
    }

    /// Handles messages until the game ends or a channel is disconnected.
    fn play(&mut self, rx: &Receiver<AdmiraltyToShip>, tx: &Sender<ShipToAdmiralty>) -> ShipExit {
        loop {
            let Ok(message) = rx.recv() else {
                info!(target: &self.target, "channel from the Admiralty disconnected");
                return ShipExit::ChannelClosed;
            };
            debug!(target: &self.target, "received {}", summary(&message));
            match message {
                AdmiraltyToShip::Welcome(_) => warn!(target: &self.target, "ignored a second Welcome"),
                AdmiraltyToShip::RoundOpen {
                    round,
                    deadline_ms,
                    view,
                    token,
                } => {
                    if let Err(exit) = self.play_round(round, deadline_ms, &view, token, tx) {
                        return exit;
                    }
                }
                AdmiraltyToShip::RoundResult {
                    round,
                    view,
                    events,
                    inbox,
                } => self.apply_result(round, &view, &events, &inbox),
                AdmiraltyToShip::Rejected { round, reason } => {
                    warn!(target: &self.target, "submission for round {round} rejected: {reason:?}");
                }
                AdmiraltyToShip::GameOver { round, reason, .. } => {
                    info!(target: &self.target, "game over in round {round}: {reason:?}");
                    return ShipExit::GameOver(reason);
                }
            }
        }
    }

    /// Answers one `RoundOpen` with its own round and token.
    fn play_round(
        &mut self,
        round: Round,
        deadline_ms: u32,
        view: &ShipView,
        token: TurnToken,
        tx: &Sender<ShipToAdmiralty>,
    ) -> Result<(), ShipExit> {
        let received = Instant::now();
        self.apply_view(round, view);
        let action = decide(&self.state);
        let elapsed = received.elapsed();
        if elapsed > time_budget(deadline_ms) {
            warn!(target: &self.target, "round {round}: decided in {elapsed:?}, deadline is {deadline_ms} ms");
        }
        let submit = ShipToAdmiralty::Submit {
            round,
            token,
            action,
            outbox: Vec::new(),
        };
        debug!(target: &self.target, "sending {submit:?}");
        tx.send(submit).map_err(|_| {
            info!(target: &self.target, "channel to the Admiralty disconnected");
            ShipExit::ChannelClosed
        })
    }

    /// Applies the events, then the view, of a resolved round. The inbox is only counted.
    fn apply_result(&mut self, round: Round, view: &ShipView, events: &[Event], inbox: &[Delivered]) {
        for event in events {
            self.apply_event(event);
        }
        self.apply_view(round, view);
        if !inbox.is_empty() {
            debug!(target: &self.target, "round {round}: discarded {} letters from rivals", inbox.len());
        }
    }

    /// Copies our position, hull and mooring into the state.
    fn apply_view(&mut self, round: Round, view: &ShipView) {
        match &view.ship_status {
            ShipStatus::Afloat {
                position, hull, moored, ..
            } => {
                if !moored {
                    self.moored_at = None;
                }
                let status = OwnStatus {
                    position: *position,
                    hull: *hull,
                    moored_at: self.moored_at,
                };
                if let Err(error) = self.state.update(round, status) {
                    warn!(target: &self.target, "round {round}: view not applied: {error}");
                }
            }
            ShipStatus::Sunk { sunk_round, .. } => {
                info!(target: &self.target, "view says we sank in round {sunk_round}");
            }
        }
    }

    /// Updates the state with one event; events the Ship does not use yet are ignored.
    fn apply_event(&mut self, event: &Event) {
        match event {
            Event::Moored { island } => self.moored_at = Some(*island),
            Event::Answered { island, answer } => match answer {
                IslandResponse::Respond(clue) => {
                    if let Err(error) = self.state.record_island_clue(*island, *clue) {
                        warn!(target: &self.target, "Clue from {island:?} not applied: {error}");
                    }
                }
                IslandResponse::NothingMore => self.state.mark_full_strength(*island),
                other => debug!(target: &self.target, "{island:?} answered {other:?}"),
            },
            Event::Declared { cell, .. } => {
                if let Err(error) = self.state.eliminate_declared(*cell) {
                    warn!(target: &self.target, "declared cell {cell:?} not eliminated: {error}");
                }
            }
            _ => {}
        }
    }
}
