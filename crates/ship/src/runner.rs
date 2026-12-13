//! The Ship's thread: talks to the Admiralty over its two channel endpoints.
//!
//! The runner translates each message into calls on [`ShipState`], on every `RoundOpen` the Ship
//! picks an [`Action`] and sends it back. The code is the same in both turn modes.

use std::time::{Duration, Instant};

use ap_2026_common_code::geometry::DefaultMap;
use ap_2026_common_code::islandtrait::island::IslandResponse;
use ap_2026_common_code::messages::api::ship::{ShipChannelManager, ShipMessageManager};
use ap_2026_common_code::messages::messages::communication_utils::CommsOutcome;
use ap_2026_common_code::messages::messages::info_types::{Action, Delivered, EndReason};
use ap_2026_common_code::messages::messages::message_types::{AdmiraltyToShip, ShipToAdmiralty};
use ap_2026_common_code::shared::{IslandId, Round, TurnToken};
use ap_2026_common_code::shiptrait::ship_trait::ShipTrait;
use ap_2026_common_code::views::{Event, Rejection, ShipStatus, ShipView};
use log::{debug, info, warn};

use crate::brain::Action as BrainAction;
use crate::{OwnStatus, ShipState};

/// Log target used before `Welcome` tells the Ship its id.
const PRE_WELCOME_LOG_TARGET: &str = "ship";

/// The Ship, as the WG [`ShipTrait`] describes it.
pub struct RusteinShip {
    /// The endpoints to the Admiralty, up until [`ShipTrait::run`] takes them.
    channels: Option<ShipChannelManager<DefaultMap>>,
}

impl ShipTrait<DefaultMap> for RusteinShip {
    fn new(channels: ShipChannelManager<DefaultMap>) -> Self {
        Self {
            channels: Some(channels),
        }
    }

    /// Plays the game, if called more than once it does nothing.
    ///
    /// # Panics
    ///
    /// Might panic because of `run_ship`, if the map in `Welcome` breaks the contract of `Map::radius`, as
    /// [`ShipState::new`] does, or if a cell coordinate overflows `i32`, as
    /// [`crate::brain::decide`] does. Neither can happen with a valid map.
    fn run(&mut self) {
        if let Some(channels) = self.channels.take() {
            let exit = run_ship(channels);
            info!(target: PRE_WELCOME_LOG_TARGET, "ship stopped: {exit:?}");
        }
    }
}

/// How the game ended for this Ship.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShipExit {
    /// The Admiralty sent `GameOver`.
    GameOver(EndReason),
    /// One of the two channel endpoints was closed.
    ChannelClosed,
    /// `Welcome` described a game the Ship can't play, (e.g. an id with no corner).
    InvalidWelcome,
    /// A `RoundResult` said that the ship has sunk.
    Sunk,
}

/// Runs a Ship until it sinks or the game is over.
///
/// Messages that arrive before `Welcome` are logged and ignored. After that, every `RoundOpen`
/// gets exactly one `Submit` with that `RoundOpen`'s round and token. Letters from other Ships
/// are counted and thrown away. Every message sent or received is logged with target `ship::<id>`.
///
/// Returns when `GameOver` arrives, when a `RoundResult` reports that the ship has sunk, when either
/// endpoint is disconnected, or when `Welcome` can't initialise the state. It sends nothing
/// after that.
///
/// # Panics
///
/// Might panic if the map in `Welcome` breaks the contract of `Map::radius`, as
/// [`ShipState::new`] does, or if a cell coordinate overflows `i32`, as
/// [`crate::brain::decide`] does. Neither can happen with a valid map.
fn run_ship(channels: ShipChannelManager<DefaultMap>) -> ShipExit {
    let exit = match wait_for_welcome(&channels) {
        Ok(welcome) => match ShipSession::new(welcome) {
            Some(mut ship) => ship.play(&channels),
            None => ShipExit::InvalidWelcome,
        },
        Err(exit) => exit,
    };
    drop(channels);
    exit
}

/// The next message from Admiralty, or `None` once its endpoint is disconnected.
fn receive(channels: &ShipChannelManager<DefaultMap>) -> Option<AdmiraltyToShip<DefaultMap>> {
    match channels.receive_from_admiralty() {
        CommsOutcome::Success(message) => message,
        CommsOutcome::Full | CommsOutcome::TimeOut | CommsOutcome::NonExistent => None,
    }
}

/// Waits for `Welcome`, logging and ignoring anything else.
fn wait_for_welcome(channels: &ShipChannelManager<DefaultMap>) -> Result<AdmiraltyToShip<DefaultMap>, ShipExit> {
    loop {
        let Some(message) = receive(channels) else {
            info!(target: PRE_WELCOME_LOG_TARGET, "channel disconnected before Welcome");
            return Err(ShipExit::ChannelClosed);
        };
        debug!(target: PRE_WELCOME_LOG_TARGET, "received {}", summary(&message));
        match message {
            welcome @ AdmiraltyToShip::Welcome { .. } => return Ok(welcome),
            other => warn!(target: PRE_WELCOME_LOG_TARGET, "ignored before Welcome: {}", summary(&other)),
        }
    }
}

/// Asks for the `BrainAction` from `brain::decide` and then converts it into an `Action`.
fn decide(state: &ShipState) -> Action {
    match crate::brain::decide(state) {
        BrainAction::Move { to } => Action::Move { to },
        BrainAction::Moor { island } => Action::Moor { island },
        BrainAction::AskClue => Action::AskClue,
        BrainAction::Declare => Action::Declare,
        BrainAction::Hold => Action::Hold,
    }
}

/// The time we allow ourselves to decide: 80% of the deadline, so the answer leaves in time.
fn time_budget(deadline_ms: u32) -> Duration {
    Duration::from_millis(u64::from(deadline_ms) * 4 / 5)
}

/// A short description of a message for the logs.
fn summary(message: &AdmiraltyToShip<DefaultMap>) -> String {
    match message {
        // Say who the Welcome is for.
        AdmiraltyToShip::Welcome { ship, .. } => format!("Welcome for {ship:?}"),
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
struct ShipSession {
    /// What the Ship knows.
    state: ShipState,
    /// Log target, `ship::<id>`.
    target: String,
    /// The Island we are moored at.
    moored_at: Option<IslandId>,
}

impl ShipSession {
    /// Builds the state from `Welcome`, or logs why it can't.
    fn new(welcome: AdmiraltyToShip<DefaultMap>) -> Option<Self> {
        let AdmiraltyToShip::Welcome {
            ship,
            params,
            map,
            weather_seed,
            ..
        } = welcome
        else {
            return None;
        };
        let target = format!("ship::{}", ship.0);
        match ShipState::new(ship, params, map, weather_seed) {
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
    fn play(&mut self, channels: &ShipChannelManager<DefaultMap>) -> ShipExit {
        loop {
            let Some(message) = receive(channels) else {
                info!(target: &self.target, "channel from the Admiralty disconnected");
                return ShipExit::ChannelClosed;
            };
            debug!(target: &self.target, "received {}", summary(&message));
            match message {
                AdmiraltyToShip::Welcome { .. } => warn!(target: &self.target, "ignored a second Welcome"),
                AdmiraltyToShip::RoundOpen {
                    round,
                    deadline_ms,
                    view,
                    token,
                } => {
                    if let Err(exit) = self.play_round(round, deadline_ms, &view, token, channels) {
                        return exit;
                    }
                }
                AdmiraltyToShip::RoundResult {
                    round,
                    events,
                    inbox,
                    rejected,
                } => {
                    if self.apply_result(round, &events, &inbox, rejected) {
                        info!(target: &self.target, "the ship has sunk in round {round}");
                        return ShipExit::Sunk;
                    }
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
        channels: &ShipChannelManager<DefaultMap>,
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
        match channels.send_to_admiralty(submit) {
            CommsOutcome::Success(_) => Ok(()),
            CommsOutcome::NonExistent => {
                info!(target: &self.target, "channel to the Admiralty disconnected");
                Err(ShipExit::ChannelClosed)
            }
            CommsOutcome::Full | CommsOutcome::TimeOut => {
                warn!(target: &self.target, "round {round}: Submit not delivered");
                Ok(())
            }
        }
    }

    /// Applies the events of a resolved round. The inbox is only counted. Returns whether the ship has sunk.
    fn apply_result(
        &mut self,
        round: Round,
        events: &[Event],
        inbox: &[Delivered],
        rejected: Option<Rejection>,
    ) -> bool {
        if let Some(reason) = rejected {
            warn!(target: &self.target, "submission for round {round} rejected: {reason:?}");
        }
        for event in events {
            self.apply_event(event);
        }
        if !inbox.is_empty() {
            debug!(target: &self.target, "round {round}: discarded {} letters from rivals", inbox.len());
        }
        let me = self.state.id();
        events
            .iter()
            .any(|event| matches!(event, Event::Sunk { ship, .. } if *ship == me))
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ap_2026_common_code::clues::Clue;
    use ap_2026_common_code::geometry::{Cell, Map, Terrain};
    use ap_2026_common_code::messages::channels::channel_generation::{ChannelGenerationInterface, ChannelGenerator};
    use ap_2026_common_code::messages::channels::channel_types::AdmiraltyToShipChannel;
    use ap_2026_common_code::shared::{Params, ShipId};
    use ap_2026_common_code::views::KeyedSource;

    use super::*;

    const RADIUS: u32 = 5;
    const ORIGIN: Cell = Cell { q: 0, r: 0 };
    const SHIP: ShipId = ShipId(0);
    const ISLAND: IslandId = IslandId(3);

    /// A `ShipInfo` in which no Ship is in sight.
    #[derive(Debug)]
    struct Unseen;

    impl KeyedSource for Unseen {
        type Key = ShipId;
        type Value = Option<Cell>;

        fn iter(&self) -> Box<dyn Iterator<Item = (ShipId, &Option<Cell>)> + '_> {
            Box::new(std::iter::empty())
        }

        fn get(&self, _key: ShipId) -> &Option<Cell> {
            &None
        }
    }

    /// A radius-`RADIUS` sea of clear water.
    fn sea() -> DefaultMap {
        DefaultMap::try_new(RADIUS, ORIGIN.disc(RADIUS).map(|cell| (cell, Terrain::Clear)))
            .expect("the disc is a complete map")
    }

    fn welcome(ship: ShipId) -> AdmiraltyToShip<DefaultMap> {
        AdmiraltyToShip::Welcome {
            ship,
            roster: ShipId::ALL.to_vec(),
            params: Params::default(),
            map: sea(),
            weather_seed: 7,
        }
    }

    fn afloat(position: Cell, hull: u32, moored: bool) -> ShipView {
        ShipView {
            ship_position: Box::new(Unseen),
            ship_status: ShipStatus::Afloat {
                position,
                hull,
                moored,
                ally: None,
                owned_clues: BTreeSet::new(),
            },
        }
    }

    fn sunk(sunk_round: Round) -> ShipView {
        ShipView {
            ship_position: Box::new(Unseen),
            ship_status: ShipStatus::Sunk {
                sunk_round,
                full_strength_clues_at_sinking: 0,
            },
        }
    }

    fn round_open(round: Round, nonce: u64) -> AdmiraltyToShip<DefaultMap> {
        AdmiraltyToShip::RoundOpen {
            round,
            deadline_ms: 1_000,
            view: afloat(ORIGIN, 3, false),
            token: TurnToken::new(nonce),
        }
    }

    fn round_result(
        round: Round,
        events: Vec<Event>,
        inbox: Vec<Delivered>,
        rejected: Option<Rejection>,
    ) -> AdmiraltyToShip<DefaultMap> {
        AdmiraltyToShip::RoundResult {
            round,
            events,
            inbox,
            rejected,
        }
    }

    fn game_over(round: Round, reason: EndReason) -> AdmiraltyToShip<DefaultMap> {
        AdmiraltyToShip::GameOver {
            round,
            reason,
            outcome: None,
        }
    }

    /// The Admiralty's raw endpoints and the Ship's manager of one pair of channels holding
    /// `capacity` messages each.
    fn channels(capacity: usize) -> (AdmiraltyToShipChannel<DefaultMap>, ShipChannelManager<DefaultMap>) {
        let mut generator = ChannelGenerator::generate_channels([SHIP].into_iter(), capacity);
        let mut admiralty = generator.get_admiralty_endpoints().ships;
        let ship = ShipChannelManager::new(&mut generator, SHIP);
        (admiralty.remove(&SHIP).expect("generated for SHIP"), ship)
    }

    /// Sends `messages` to the Ship's channel.
    fn send_all(admiralty: &AdmiraltyToShipChannel<DefaultMap>, messages: Vec<AdmiraltyToShip<DefaultMap>>) {
        for message in messages {
            admiralty.tx.send(message).expect("the Ship's receiver is alive");
        }
    }

    /// Runs a Ship on `messages`, then on a closed channel, and returns how it ended and what it sent.
    fn run(messages: Vec<AdmiraltyToShip<DefaultMap>>) -> (ShipExit, Vec<ShipToAdmiralty>) {
        let (admiralty, ship) = channels(16);
        send_all(&admiralty, messages);
        let AdmiraltyToShipChannel { tx, rx } = admiralty;
        drop(tx);
        let exit = run_ship(ship);
        (exit, rx.try_iter().collect())
    }

    /// The round and token of every `Submit`; panics if one carries letters, which the Ship never sends.
    fn rounds_and_tokens(sent: &[ShipToAdmiralty]) -> Vec<(Round, TurnToken)> {
        sent.iter()
            .map(
                |ShipToAdmiralty::Submit {
                     round, token, outbox, ..
                 }| {
                    assert!(outbox.is_empty(), "the Ship sent letters");
                    (*round, token.clone())
                },
            )
            .collect()
    }

    fn new_ship() -> ShipSession {
        ShipSession::new(welcome(SHIP)).expect("valid Welcome")
    }

    #[test]
    fn closed_before_welcome() {
        assert_eq!(run(Vec::new()), (ShipExit::ChannelClosed, Vec::new()));
    }

    #[test]
    fn messages_before_welcome_are_ignored() {
        let (exit, sent) = run(vec![
            round_open(1, 10),
            game_over(1, EndReason::RoundCap),
            welcome(SHIP),
            round_open(2, 20),
        ]);

        assert_eq!(exit, ShipExit::ChannelClosed);
        assert_eq!(rounds_and_tokens(&sent), vec![(2, TurnToken::new(20))]);
    }

    #[test]
    fn welcome_without_a_corner_is_invalid() {
        let (exit, sent) = run(vec![welcome(ShipId(6)), round_open(1, 10)]);

        assert_eq!(exit, ShipExit::InvalidWelcome);
        assert_eq!(sent, Vec::new());
    }

    #[test]
    fn ship_is_built_only_from_welcome() {
        assert!(ShipSession::new(round_open(1, 10)).is_none());
        assert!(ShipSession::new(game_over(1, EndReason::RoundCap)).is_none());
    }

    #[test]
    fn each_round_open_gets_one_submit_with_its_round_and_token() {
        let (exit, sent) = run(vec![
            welcome(SHIP),
            round_open(1, 11),
            round_result(1, Vec::new(), Vec::new(), None),
            round_open(2, 22),
            round_result(2, Vec::new(), Vec::new(), None),
            round_open(3, 33),
        ]);

        assert_eq!(exit, ShipExit::ChannelClosed);
        assert_eq!(
            rounds_and_tokens(&sent),
            vec![
                (1, TurnToken::new(11)),
                (2, TurnToken::new(22)),
                (3, TurnToken::new(33))
            ]
        );
    }

    #[test]
    fn game_over_ends_the_game_and_nothing_is_sent_after_it() {
        for reason in [EndReason::Sunk, EndReason::Declared, EndReason::RoundCap] {
            let (exit, sent) = run(vec![
                welcome(SHIP),
                round_open(1, 10),
                game_over(1, reason),
                round_open(2, 20),
            ]);

            assert_eq!(exit, ShipExit::GameOver(reason));
            assert_eq!(rounds_and_tokens(&sent), vec![(1, TurnToken::new(10))]);
        }
    }

    #[test]
    fn second_welcome_rejection_and_letters_do_not_stop_the_game() {
        let letter = Delivered {
            round: 1,
            from: ShipId(1),
            clues: vec![Clue::Within {
                centre: ORIGIN,
                radius: 0,
            }],
            text: "the Treasure is here".to_owned(),
        };
        let (exit, sent) = run(vec![
            welcome(SHIP),
            round_open(1, 10),
            welcome(ShipId(1)),
            round_result(1, Vec::new(), vec![letter], Some(Rejection::NotANeighbour)),
            round_open(2, 20),
            game_over(2, EndReason::RoundCap),
        ]);

        assert_eq!(exit, ShipExit::GameOver(EndReason::RoundCap));
        assert_eq!(
            rounds_and_tokens(&sent),
            vec![(1, TurnToken::new(10)), (2, TurnToken::new(20))]
        );
    }

    #[test]
    fn own_sinking_ends_the_game_and_nothing_is_sent_after_it() {
        for by in [Some(ShipId(1)), None] {
            let (exit, sent) = run(vec![
                welcome(SHIP),
                round_open(1, 10),
                round_result(1, vec![Event::Sunk { ship: SHIP, by }], Vec::new(), None),
                round_open(2, 20),
            ]);

            assert_eq!(exit, ShipExit::Sunk, "sunk by {by:?}");
            assert_eq!(rounds_and_tokens(&sent), vec![(1, TurnToken::new(10))]);
        }
    }

    #[test]
    fn another_ship_sinking_does_not_end_the_game() {
        let (exit, sent) = run(vec![
            welcome(SHIP),
            round_open(1, 10),
            round_result(
                1,
                vec![Event::Sunk {
                    ship: ShipId(1),
                    by: Some(SHIP),
                }],
                Vec::new(),
                None,
            ),
            round_open(2, 20),
        ]);

        assert_eq!(exit, ShipExit::ChannelClosed);
        assert_eq!(
            rounds_and_tokens(&sent),
            vec![(1, TurnToken::new(10)), (2, TurnToken::new(20))]
        );
    }

    #[test]
    fn apply_result_reports_only_our_own_sinking() {
        let mut ship = new_ship();
        let sunk = |ship| Event::Sunk { ship, by: None };

        assert!(!ship.apply_result(1, &[], &[], None));
        assert!(!ship.apply_result(1, &[sunk(ShipId(1)), sunk(ShipId(5))], &[], None));
        assert!(ship.apply_result(1, &[sunk(ShipId(1)), sunk(SHIP)], &[], None));
    }

    #[test]
    fn closed_channel_to_the_admiralty_ends_the_game() {
        let (admiralty, ship) = channels(16);
        send_all(
            &admiralty,
            vec![welcome(SHIP), round_open(1, 10), game_over(1, EndReason::RoundCap)],
        );
        drop(admiralty.rx);

        assert_eq!(run_ship(ship), ShipExit::ChannelClosed);
    }

    #[test]
    fn endpoints_are_dropped_on_return() {
        let (admiralty, ship) = channels(16);
        send_all(
            &admiralty,
            vec![
                game_over(0, EndReason::Declared),
                welcome(SHIP),
                game_over(1, EndReason::Declared),
            ],
        );

        assert_eq!(run_ship(ship), ShipExit::GameOver(EndReason::Declared));
        assert!(admiralty.rx.recv().is_err(), "the Ship's sender is still alive");
        assert!(
            admiralty.tx.send(round_open(2, 20)).is_err(),
            "the Ship's receiver is still alive"
        );
    }

    #[test]
    fn rustein_ship_plays_once() {
        let (admiralty, channels) = channels(16);
        send_all(
            &admiralty,
            vec![welcome(SHIP), round_open(1, 10), game_over(1, EndReason::RoundCap)],
        );
        let mut ship = RusteinShip::new(channels);

        ship.run();
        ship.run();

        let sent: Vec<_> = admiralty.rx.try_iter().collect();
        assert_eq!(rounds_and_tokens(&sent), vec![(1, TurnToken::new(10))]);
        assert!(admiralty.rx.recv().is_err(), "the Ship's sender is still alive");
    }

    #[test]
    fn round_open_view_is_applied_before_deciding() {
        let mut ship = new_ship();
        let (admiralty, channels) = channels(16);
        let cell = Cell { q: -1, r: 1 };

        let result = ship.play_round(6, 1_000, &afloat(cell, 2, false), TurnToken::new(60), &channels);

        assert_eq!(result, Ok(()));
        assert_eq!(ship.state.round(), 6);
        assert_eq!(ship.state.position(), cell);
        assert_eq!(
            admiralty.rx.try_iter().collect::<Vec<_>>(),
            vec![ShipToAdmiralty::Submit {
                round: 6,
                token: TurnToken::new(60),
                action: decide(&ship.state),
                outbox: Vec::new(),
            }]
        );
    }

    #[test]
    fn submit_to_a_full_channel_is_dropped_and_the_game_goes_on() {
        let mut ship = new_ship();
        let (admiralty, channels) = channels(1);
        let view = afloat(ORIGIN, 3, false);

        assert_eq!(ship.play_round(1, 1_000, &view, TurnToken::new(10), &channels), Ok(()));
        assert_eq!(ship.play_round(2, 1_000, &view, TurnToken::new(20), &channels), Ok(()));

        let sent: Vec<_> = admiralty.rx.try_iter().collect();
        assert_eq!(rounds_and_tokens(&sent), vec![(1, TurnToken::new(10))]);
    }

    #[test]
    fn afloat_view_is_copied_into_the_state() {
        let mut ship = new_ship();
        let cell = Cell { q: 1, r: -1 };

        ship.apply_view(4, &afloat(cell, 1, false));

        assert_eq!(ship.state.round(), 4);
        assert_eq!(ship.state.position(), cell);
        assert_eq!(ship.state.hull(), 1);
        assert_eq!(ship.state.moored_at(), None);
    }

    #[test]
    fn moored_event_then_unmoored_view() {
        let mut ship = new_ship();

        ship.apply_result(1, &[Event::Moored { island: ISLAND }], &[], None);
        ship.apply_view(1, &afloat(ORIGIN, 3, true));
        assert_eq!(ship.state.moored_at(), Some(ISLAND));
        assert!(ship.state.islands().contains_key(&ISLAND));

        ship.apply_view(2, &afloat(ORIGIN, 3, true));
        assert_eq!(ship.state.moored_at(), Some(ISLAND), "still moored at the same Island");

        ship.apply_view(3, &afloat(ORIGIN, 3, false));
        assert_eq!(ship.state.moored_at(), None);

        ship.apply_view(4, &afloat(ORIGIN, 3, true));
        assert_eq!(ship.state.moored_at(), None, "moored again without a Moored event");
    }

    #[test]
    fn island_clue_is_recorded() {
        let mut ship = new_ship();
        let clue = Clue::Within {
            centre: ORIGIN,
            radius: 2,
        };

        ship.apply_event(&Event::Answered {
            island: ISLAND,
            answer: IslandResponse::Respond(clue),
        });

        assert!(ship.state.certain_clues().contains(&clue));
        assert!(ship.state.islands()[&ISLAND].clues.contains(&clue));
        assert!(ship.state.candidates().iter().all(|&cell| clue.holds(cell)));
    }

    #[test]
    fn contradictory_clue_is_not_applied() {
        let mut ship = new_ship();
        let before = ship.state.candidates().clone();
        let corner = ship.state.map().corners()[0];

        ship.apply_event(&Event::Answered {
            island: ISLAND,
            answer: IslandResponse::Respond(Clue::Within {
                centre: corner,
                radius: 0,
            }),
        });

        assert_eq!(ship.state.candidates(), &before);
        assert!(ship.state.certain_clues().is_empty());
        assert!(!ship.state.islands().contains_key(&ISLAND));
    }

    #[test]
    fn nothing_more_marks_full_strength() {
        let mut ship = new_ship();

        ship.apply_event(&Event::Answered {
            island: ISLAND,
            answer: IslandResponse::NothingMore,
        });

        assert!(ship.state.islands()[&ISLAND].full_strength);
    }

    #[test]
    fn other_answers_and_events_change_nothing() {
        let mut ship = new_ship();
        let before = ship.state.clone();

        for event in [
            Event::Answered {
                island: ISLAND,
                answer: IslandResponse::Refused,
            },
            Event::Answered {
                island: ISLAND,
                answer: IslandResponse::Wait(2),
            },
            Event::StruckRock { ship: SHIP },
            Event::Repaired {
                island: ISLAND,
                hull: 1,
            },
        ] {
            ship.apply_event(&event);
        }

        assert_eq!(ship.moored_at, None);
        assert_eq!(ship.state.candidates(), before.candidates());
        assert_eq!(ship.state.islands(), before.islands());
        assert_eq!(ship.state.hull(), before.hull());
    }

    #[test]
    fn declared_cell_is_no_longer_a_candidate() {
        let mut ship = new_ship();
        assert!(ship.state.candidates().contains(&ORIGIN));

        ship.apply_event(&Event::Declared {
            ship: ShipId(2),
            cell: ORIGIN,
        });

        assert!(!ship.state.candidates().contains(&ORIGIN));
    }

    #[test]
    fn sunk_and_stale_views_leave_the_state_unchanged() {
        let mut ship = new_ship();
        ship.apply_view(5, &afloat(ORIGIN, 2, false));

        ship.apply_view(6, &sunk(6));
        ship.apply_view(3, &afloat(Cell { q: 1, r: 0 }, 1, false));

        assert_eq!(ship.state.round(), 5);
        assert_eq!(ship.state.position(), ORIGIN);
        assert_eq!(ship.state.hull(), 2);
    }

    #[test]
    fn time_budget_is_four_fifths_of_the_deadline() {
        assert_eq!(time_budget(0), Duration::ZERO);
        assert_eq!(time_budget(1_000), Duration::from_millis(800));
        assert_eq!(
            time_budget(u32::MAX),
            Duration::from_millis(u64::from(u32::MAX) * 4 / 5)
        );
    }

    #[test]
    fn summary_names_the_ship_and_counts_letters() {
        let letter = Delivered {
            round: 1,
            from: ShipId(1),
            clues: Vec::new(),
            text: "secret text".to_owned(),
        };

        assert_eq!(summary(&welcome(ShipId(4))), "Welcome for ShipId(4)");
        let text = summary(&round_result(2, Vec::new(), vec![letter.clone(), letter], None));
        assert!(text.contains("round: 2"), "{text}");
        assert!(text.contains("inbox: 2 letters"), "{text}");
        assert!(!text.contains("secret text"), "{text}");
    }
}
