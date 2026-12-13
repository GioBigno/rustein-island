//! Helpers for the integration tests of [`RusteinShip`]: a stub Admiralty that plays whole games
//! with the Ship over the WG channels, and the scenarios it plays.
//!
//! The stub knows only the rules the Ship uses (main.md §10.5): `Move` to a neighbouring clear,
//! unoccupied cell; `Moor` next to the named Island; `AskClue` answered with the Island's Clue the
//! first time and `NothingMore` after; `Declare`, which wins on the Treasure and is announced
//! otherwise; `Hold`. Every other action is rejected. Rival Ships sit on their corners and never
//! act or write, so they ignore the Ship completely.
//!
//! shortcut: no wind, rocks, vision range or hull damage; model them if the Ship starts to rely
//! on the Admiralty enforcing them.

use std::collections::{BTreeMap, BTreeSet};
use std::panic;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ap_2026_common_code::clues::Clue;
use ap_2026_common_code::geometry::{Cell, DefaultMap, Map, Terrain};
use ap_2026_common_code::islandtrait::island::IslandResponse;
use ap_2026_common_code::messages::harness_prelude::{
    Action, AdmiraltyChannelManager, AdmiraltyMessageManager, AdmiraltyToShip, CommsOutcome, Delivered, EndReason,
    ShipToAdmiralty, generate_all_channel_managers,
};
use ap_2026_common_code::shared::{IslandId, Params, Round, Seed, ShipId, TurnToken};
use ap_2026_common_code::shiptrait::ship_trait::ShipTrait;
use ap_2026_common_code::views::{Event, KeyedSource, Rejection, ShipStatus, ShipView};
use rustein_island_ship::RusteinShip;

/// The Ship under test; it starts on corner 0.
pub const SHIP: ShipId = ShipId(0);
/// Radius of every test map.
pub const RADIUS: u32 = 6;
/// The centre of the map.
pub const ORIGIN: Cell = Cell { q: 0, r: 0 };
/// Where the Treasure lies in [`two_islands`].
pub const TREASURE: Cell = ORIGIN;
/// The Island east of the Treasure in [`two_islands`].
pub const EAST: IslandId = IslandId(0);
/// The Island west of the Treasure in [`two_islands`].
pub const WEST: IslandId = IslandId(1);

/// Messages each channel holds; the stub never has more than two waiting.
const CAPACITY: usize = 16;
/// Weather seed sent in `Welcome`; the stub has no wind, so any value works.
const WEATHER_SEED: Seed = 7;
/// How long the Ship may take to return after `GameOver` before the test fails as stalled.
const EXIT_TIMEOUT: Duration = Duration::from_secs(5);

/// A game for the stub Admiralty to play.
#[derive(Clone, Debug)]
pub struct Scenario {
    /// Sent in `Welcome`; the stub uses `round_cap`, `round_deadline_ms` and `hull_strength`.
    pub params: Params,
    /// The sea. Rocks are treated as land by the stub.
    pub map: DefaultMap,
    /// The Treasure's cell.
    pub treasure: Cell,
    /// The Clue each Island gives on the first `AskClue`; Islands missing here only answer `NothingMore`.
    pub clues: BTreeMap<IslandId, Clue>,
    /// Rival Ships, still on their corners for the whole game.
    pub rivals: Vec<ShipId>,
    /// Letters delivered to the Ship in every `RoundResult`.
    pub inbox: Vec<Delivered>,
}

/// How a game played by [`play`] ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The Ship declared the Treasure's cell in this round.
    Won(Round),
    /// `Params::round_cap` was reached.
    RoundCap,
}

/// What happened in a game played by [`play`].
#[derive(Clone, Debug)]
pub struct Report {
    /// How the game ended.
    pub ending: Ending,
    /// Islands the Ship moored at, in order, once per mooring.
    pub moored: Vec<IslandId>,
    /// Cells the Ship declared, in order, the winning one included.
    pub declared: Vec<Cell>,
    /// Actions the stub refused, with their round and reason.
    pub rejected: Vec<(Round, Action, Rejection)>,
    /// Rounds in which no `Submit` arrived before the deadline; they count as `Hold`.
    pub timeouts: u32,
}

/// The map of [`two_islands`]: clear water with two one-cell Islands, east and west of the centre.
#[must_use]
pub fn two_island_map() -> DefaultMap {
    let islands = BTreeMap::from([
        (Cell { q: 3, r: 0 }, Terrain::Island(EAST)),
        (Cell { q: -3, r: 0 }, Terrain::Island(WEST)),
    ]);
    DefaultMap::try_new(
        RADIUS,
        ORIGIN
            .disc(RADIUS)
            .map(|cell| (cell, islands.get(&cell).copied().unwrap_or(Terrain::Clear))),
    )
    .expect("the disc is a complete map")
}

/// [`Params::default`] with the shape of [`two_island_map`].
#[must_use]
pub fn params() -> Params {
    Params::default()
        .with_archipelago_radius(RADIUS)
        .with_island_count(2)
        .with_cliff_count(0)
        .with_rock_count(0)
}

/// Treasure on [`TREASURE`]; each Island gives a Clue that alone leaves several cells, while
/// together they leave only the Treasure: no rivals, no letters.
#[must_use]
pub fn two_islands() -> Scenario {
    let east_of_treasure = Cell { q: 1, r: 0 };
    let west_of_treasure = Cell { q: -1, r: 0 };
    Scenario {
        params: params(),
        map: two_island_map(),
        treasure: TREASURE,
        // The only cell within 1 of both is the one between them.
        clues: BTreeMap::from([
            (
                EAST,
                Clue::Within {
                    centre: east_of_treasure,
                    radius: 1,
                },
            ),
            (
                WEST,
                Clue::Within {
                    centre: west_of_treasure,
                    radius: 1,
                },
            ),
        ]),
        rivals: Vec::new(),
        inbox: Vec::new(),
    }
}

/// Every Ship but [`SHIP`].
#[must_use]
pub fn all_rivals() -> Vec<ShipId> {
    ShipId::ALL.into_iter().filter(|&id| id != SHIP).collect()
}

/// `count` letters from `rivals` (or from `ShipId(1)` if there are none), each with invented
/// Clues that contradict the Treasure, each other, or the map.
#[must_use]
pub fn lying_letters(scenario: &Scenario, count: usize) -> Vec<Delivered> {
    let corners = scenario.map.corners();
    let senders = if scenario.rivals.is_empty() {
        vec![ShipId(1)]
    } else {
        scenario.rivals.clone()
    };
    let lies = [
        Clue::Within {
            centre: corners[3],
            radius: 0,
        },
        Clue::Beyond {
            centre: scenario.treasure,
            radius: 0,
        },
        Clue::Within {
            centre: corners[1],
            radius: 1,
        },
        Clue::Nearer {
            a: corners[4],
            b: scenario.treasure,
        },
    ];
    (0..count)
        .map(|i| Delivered {
            round: 1,
            from: senders[i % senders.len()],
            clues: vec![lies[i % lies.len()], lies[(i + 1) % lies.len()]],
            text: format!("letter {i}: the Treasure is not where you think"),
        })
        .collect()
}

/// Plays `scenario` with a [`RusteinShip`] on its own thread and returns what happened.
///
/// # Panics
///
/// Panics, failing the test, if the Ship panics (its panic is re-raised), stops before
/// `GameOver`, or does not return within a few seconds after it.
#[must_use]
pub fn play(scenario: &Scenario) -> Report {
    let (admiralty, mut ships, _cartographer) = generate_all_channel_managers::<DefaultMap>(CAPACITY);
    let channels = ships.remove(&SHIP).expect("a channel for every Ship");
    let ship = thread::spawn(move || RusteinShip::new(channels).run());
    let mut game = Game {
        admiralty,
        ship: Some(ship),
    };
    let corners = scenario.map.corners();
    let mut sea = Sea {
        position: corners[usize::from(SHIP.0)],
        moored: None,
        asked: BTreeSet::new(),
        rivals: scenario
            .rivals
            .iter()
            .map(|&id| (id, corners[usize::from(id.0)]))
            .collect(),
    };
    let mut report = Report {
        ending: Ending::RoundCap,
        moored: Vec::new(),
        declared: Vec::new(),
        rejected: Vec::new(),
        timeouts: 0,
    };
    let mut roster = vec![SHIP];
    roster.extend(&scenario.rivals);
    game.send(AdmiraltyToShip::Welcome {
        ship: SHIP,
        roster,
        params: scenario.params,
        map: scenario.map.clone(),
        weather_seed: WEATHER_SEED,
    });

    let cap = scenario.params.round_cap;
    for round in 1..=cap {
        game.send(AdmiraltyToShip::RoundOpen {
            round,
            deadline_ms: scenario.params.round_deadline_ms,
            view: sea.view(scenario),
            token: TurnToken::new(u64::from(round)),
        });
        let action = game.receive(round, &mut report);
        let (events, rejected) = match sea.resolve(action, scenario, &mut report) {
            Resolution::Won => {
                report.ending = Ending::Won(round);
                game.send(AdmiraltyToShip::GameOver {
                    round,
                    reason: EndReason::Declared,
                    outcome: None,
                });
                game.finish();
                return report;
            }
            Resolution::Applied(events) => (events, None),
            Resolution::Rejected(reason) => {
                report.rejected.push((round, action, reason));
                (Vec::new(), Some(reason))
            }
        };
        game.send(AdmiraltyToShip::RoundResult {
            round,
            events,
            inbox: scenario.inbox.clone(),
            rejected,
        });
    }
    game.send(AdmiraltyToShip::GameOver {
        round: cap,
        reason: EndReason::RoundCap,
        outcome: None,
    });
    game.finish();
    report
}

/// The Admiralty's end of a game in progress.
struct Game {
    admiralty: AdmiraltyChannelManager<DefaultMap>,
    /// The Ship's thread, until [`Game::finish`] joins it.
    ship: Option<JoinHandle<()>>,
}

impl Game {
    /// Sends `message` to the Ship.
    ///
    /// # Panics
    ///
    /// As [`Game::fail`], if the Ship is no longer listening or its channel is full.
    fn send(&mut self, message: AdmiraltyToShip<DefaultMap>) {
        if !matches!(self.admiralty.send_to_ship(SHIP, message), CommsOutcome::Success(_)) {
            self.fail("the Ship stopped listening before GameOver");
        }
    }

    /// The action the Ship submitted for `round`, or `Hold` if none came before the deadline.
    ///
    /// # Panics
    ///
    /// As [`Game::fail`], if the Ship hung up.
    fn receive(&mut self, round: Round, report: &mut Report) -> Action {
        match self.admiralty.receive_from_ship(SHIP) {
            CommsOutcome::Success(Some(ShipToAdmiralty::Submit { action, .. })) => action,
            CommsOutcome::Success(None) | CommsOutcome::TimeOut => {
                report.timeouts += 1;
                Action::Hold
            }
            CommsOutcome::Full | CommsOutcome::NonExistent => {
                self.fail(&format!("the Ship hung up in round {round}"));
            }
        }
    }

    /// Waits for the Ship's thread to return.
    ///
    /// # Panics
    ///
    /// Re-raises the Ship's panic, and panics if the thread has not returned within
    /// [`EXIT_TIMEOUT`].
    fn finish(&mut self) {
        let Some(ship) = self.ship.take() else {
            return;
        };
        let deadline = Instant::now() + EXIT_TIMEOUT;
        while !ship.is_finished() {
            assert!(Instant::now() < deadline, "the Ship did not return after GameOver");
            thread::sleep(Duration::from_millis(5));
        }
        if let Err(cause) = ship.join() {
            panic::resume_unwind(cause);
        }
    }

    /// Fails the test with `why`, unless the Ship panicked: then its panic is re-raised instead.
    ///
    /// # Panics
    ///
    /// Always.
    fn fail(&mut self, why: &str) -> ! {
        self.finish();
        panic!("{why}");
    }
}

/// The game as the stub sees it.
struct Sea {
    position: Cell,
    moored: Option<IslandId>,
    /// Islands that have already given their Clue.
    asked: BTreeSet<IslandId>,
    rivals: BTreeMap<ShipId, Cell>,
}

/// What an action did.
enum Resolution {
    /// Applied, with the events the Ship is told about.
    Applied(Vec<Event>),
    /// Refused; it counts as `Hold`.
    Rejected(Rejection),
    /// A `Declare` on the Treasure.
    Won,
}

impl Sea {
    /// What the Ship sees at the start of a round.
    fn view(&self, scenario: &Scenario) -> ShipView {
        let mut positions = [None; 6];
        positions[usize::from(SHIP.0)] = Some(self.position);
        for (&id, &cell) in &self.rivals {
            positions[usize::from(id.0)] = Some(cell);
        }
        ShipView {
            ship_position: Box::new(Positions(positions)),
            ship_status: ShipStatus::Afloat {
                position: self.position,
                hull: scenario.params.hull_strength,
                moored: self.moored.is_some(),
                ally: None,
                owned_clues: BTreeSet::new(),
            },
        }
    }

    /// Applies `action` with the stub's rules and records it in `report`.
    fn resolve(&mut self, action: Action, scenario: &Scenario, report: &mut Report) -> Resolution {
        let map = &scenario.map;
        match action {
            Action::Move { to } => {
                let rejection = if self.position.distance(to) != 1 {
                    Some(Rejection::NotANeighbour)
                } else if !map.contains(to) {
                    Some(Rejection::OutsideArchipelago)
                } else if map.terrain(to) != Some(Terrain::Clear) {
                    Some(Rejection::CellIsLand)
                } else if self.rivals.values().any(|&cell| cell == to) {
                    Some(Rejection::CellOccupied)
                } else {
                    None
                };
                if let Some(reason) = rejection {
                    return Resolution::Rejected(reason);
                }
                self.position = to;
                self.moored = None;
                Resolution::Applied(Vec::new())
            }
            Action::Moor { island } => {
                let adjacent = self
                    .position
                    .neighbours()
                    .into_iter()
                    .any(|cell| map.terrain(cell) == Some(Terrain::Island(island)));
                if !adjacent {
                    return Resolution::Rejected(Rejection::NotANeighbour);
                }
                self.moored = Some(island);
                report.moored.push(island);
                Resolution::Applied(vec![Event::Moored { island }])
            }
            Action::AskClue => {
                let Some(island) = self.moored else {
                    return Resolution::Rejected(Rejection::NotMoored);
                };
                let answer = match scenario.clues.get(&island) {
                    Some(&clue) if self.asked.insert(island) => IslandResponse::Respond(clue),
                    _ => IslandResponse::NothingMore,
                };
                Resolution::Applied(vec![Event::Answered { island, answer }])
            }
            Action::Declare => {
                report.declared.push(self.position);
                if self.position == scenario.treasure {
                    Resolution::Won
                } else {
                    Resolution::Applied(vec![Event::Declared {
                        ship: SHIP,
                        cell: self.position,
                    }])
                }
            }
            Action::Hold => Resolution::Applied(Vec::new()),
            _ => Resolution::Rejected(Rejection::OutOfRange),
        }
    }
}

/// Where each Ship is, indexed by `ShipId`.
#[derive(Debug)]
struct Positions([Option<Cell>; 6]);

impl KeyedSource for Positions {
    type Key = ShipId;
    type Value = Option<Cell>;

    fn iter(&self) -> Box<dyn Iterator<Item = (ShipId, &Option<Cell>)> + '_> {
        Box::new(ShipId::ALL.into_iter().zip(&self.0))
    }

    /// # Panics
    ///
    /// Panics if `key` is not one of the six game Ships.
    fn get(&self, key: ShipId) -> &Option<Cell> {
        &self.0[usize::from(key.0)]
    }
}
