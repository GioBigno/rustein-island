//! What the Ship knows: its own status, the Islands it visited and the cells that may hold the Treasure.
//!
//! Only *certain* Clues (given to us by an Island) go through [`ShipState::add_clue`]. Clues from
//! other Ships or inherited by sinking one are not handled here (main.md §3.2, §5.6).

use std::collections::{BTreeMap, BTreeSet};

use ap_2026_common_code::clues::Clue;
use ap_2026_common_code::geometry::{Cell, DefaultMap, Map, Terrain};
use ap_2026_common_code::shared::{IslandId, Params, Round, Seed, ShipId};

/// Errors returned by [`ShipState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateError {
    /// The `ShipId` does not name one of the six corners of the map.
    InvalidShipId(ShipId),
    /// The map leaves no cell where the Treasure could lie (main.md §2.3 step 7).
    NoCandidates,
    /// A view for a round older than the last one we were told about; the state was left unchanged.
    StaleRound {
        /// The round we already know about.
        current: Round,
        /// The older round the view was for.
        got: Round,
    },
    /// Applying the change would leave no candidate cell; the state was left unchanged.
    Contradiction,
    /// No cell of the map belongs to this Island; the state was left unchanged.
    UnknownIsland(IslandId),
    /// This Island never gave us a Clue, so we cannot hold one at full strength; the state was left unchanged.
    NoClueFromIsland(IslandId),
}

/// Our own status as read from a round's view.
///
/// TODO: replace with `views::ShipStatus` once the WG merges it into main.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnStatus {
    /// The cell we are in.
    pub position: Cell,
    /// Remaining hull, between 0 and `Params::hull_strength`.
    pub hull: u32,
    /// The Island we are moored at, if any.
    pub moored_at: Option<IslandId>,
}

/// What we know about one Island we have moored at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IslandRecord {
    /// Every Clue this Island gave us, possibly in different strengths. All of them are true.
    pub clues: BTreeSet<Clue>,
    /// The Island said it has nothing more to offer us, so we hold its Clue at full strength.
    ///
    /// TODO: a plain flag does not say *which* of `clues` is the full-strength one. Replace it with
    /// an `Option<Clue>` if the strategy or the end-of-game ranking ever needs to know.
    pub full_strength: bool,
}

/// The Ship's memory for the whole game.
///
/// Generic over the map so tests can use a small hand-made sea; the game uses [`DefaultMap`].
#[derive(Clone, Debug)]
pub struct ShipState<M: Map = DefaultMap> {
    id: ShipId,
    params: Params,
    map: M,
    weather_seed: Seed,
    round: Round,
    position: Cell,
    hull: u32,
    moored_at: Option<IslandId>,
    islands: BTreeMap<IslandId, IslandRecord>,
    certain_clues: BTreeSet<Clue>,
    candidates: BTreeSet<Cell>,
}

impl<M: Map> ShipState<M> {
    /// Builds the state from what `Welcome` carries.
    ///
    /// The Ship starts on corner `id` (main.md §5.1) with a full hull, and the candidates are every
    /// cell allowed by main.md §2.3 step 7.
    ///
    /// # Errors
    ///
    /// - [`StateError::InvalidShipId`] if `id` does not name a corner of `map`.
    /// - [`StateError::NoCandidates`] if no cell of `map` could hold the Treasure.
    pub fn new(id: ShipId, params: Params, map: M, weather_seed: Seed) -> Result<Self, StateError> {
        let position = *map
            .corners()
            .get(usize::from(id.0))
            .ok_or(StateError::InvalidShipId(id))?;
        let candidates = initial_candidates(&map);
        if candidates.is_empty() {
            return Err(StateError::NoCandidates);
        }
        Ok(Self {
            id,
            params,
            map,
            weather_seed,
            round: 0,
            position,
            hull: params.hull_strength,
            moored_at: None,
            islands: BTreeMap::new(),
            certain_clues: BTreeSet::new(),
            candidates,
        })
    }

    /// Copies round, position, hull and mooring from a view of round `round`.
    /// A view for the current round is accepted again. Values are stored as they arrive:
    /// checking them is the Chart's job, not ours.
    ///
    /// Being moored at an Island records it as visited in [`Self::islands`], even before it gives us a Clue.
    ///
    /// # Errors
    ///
    /// [`StateError::StaleRound`] if `round` is older than [`Self::round`]; the state is left
    /// unchanged.
    pub fn update(&mut self, round: Round, status: OwnStatus) -> Result<(), StateError> {
        if round < self.round {
            return Err(StateError::StaleRound {
                current: self.round,
                got: round,
            });
        }
        self.round = round;
        self.position = status.position;
        self.hull = status.hull;
        self.moored_at = status.moored_at;
        if let Some(island) = status.moored_at {
            self.islands.entry(island).or_default();
        }
        Ok(())
    }

    /// Adds a certain Clue and removes every candidate it rules out.
    ///
    /// # Panics
    ///
    /// May panic if `clue` names a cell with coordinates close to the limits of `i32`, as
    /// [`Clue::holds`] does. Clues given by an Island never do.
    ///
    /// # Errors
    ///
    /// [`StateError::Contradiction`] if no candidate would survive; the state is left unchanged.
    pub fn add_clue(&mut self, clue: Clue) -> Result<(), StateError> {
        if !self.candidates.iter().any(|&cell| clue.holds(cell)) {
            return Err(StateError::Contradiction);
        }
        self.candidates.retain(|&cell| clue.holds(cell));
        self.certain_clues.insert(clue);

        Ok(())
    }

    /// Applies a Clue given by `island` with [`Self::add_clue`] and keeps it in that Island's record.
    ///
    /// # Panics
    ///
    /// The same as [`Self::add_clue`].
    ///
    /// # Errors
    ///
    /// - [`StateError::UnknownIsland`] if no cell of the map belongs to `island`.
    /// - [`StateError::Contradiction`] as in [`Self::add_clue`].
    ///
    /// On error nothing is recorded and the candidates are unchanged.
    pub fn record_island_clue(&mut self, island: IslandId, clue: Clue) -> Result<(), StateError> {
        if !self.island_on_map(island) {
            return Err(StateError::UnknownIsland(island));
        }
        self.add_clue(clue)?;
        self.islands.entry(island).or_default().clues.insert(clue);

        Ok(())
    }

    /// Whether any cell of the map belongs to `island`.
    fn island_on_map(&self, island: IslandId) -> bool {
        Cell { q: 0, r: 0 }
            .disc(self.map.radius())
            .any(|cell| self.map.terrain(cell) == Some(Terrain::Island(island)))
    }

    /// Marks that `island` has nothing more to offer us, so we hold its Clue at full strength
    /// (main.md §4.1). Marking it again changes nothing.
    ///
    /// TODO: call it from the adapter once the `Island` trait says how this is signalled.
    ///
    /// # Errors
    ///
    /// - [`StateError::UnknownIsland`] if no cell of the map belongs to `island`.
    /// - [`StateError::NoClueFromIsland`] if `island` never gave us a Clue.
    ///
    /// On error the state is left unchanged.
    pub fn mark_full_strength(&mut self, island: IslandId) -> Result<(), StateError> {
        if !self.island_on_map(island) {
            return Err(StateError::UnknownIsland(island));
        }
        match self.islands.get_mut(&island) {
            Some(record) if !record.clues.is_empty() => {
                record.full_strength = true;
                Ok(())
            }
            _ => Err(StateError::NoClueFromIsland(island)),
        }
    }

    /// Removes `cell` after a `Declare` on it was announced and the game went on (main.md §6.6):
    /// a correct declaration ends the game, so this one was wrong. Our own wrong `Declare` counts too.
    ///
    /// A cell that is not a candidate is ignored: we had already ruled it out ourselves.
    ///
    /// TODO: remember who declared which cell, once the WG fixes the `Declare` event; a rival's
    /// declaration shows where it believes the Treasure is.
    ///
    /// # Errors
    ///
    /// [`StateError::Contradiction`] if `cell` is the last candidate; the state is left unchanged.
    pub fn eliminate_declared(&mut self, cell: Cell) -> Result<(), StateError> {
        if self.solved_treasure() == Some(cell) {
            return Err(StateError::Contradiction);
        }
        self.candidates.remove(&cell);

        Ok(())
    }

    /// The Treasure's cell, once exactly one candidate is left.
    #[must_use]
    pub fn solved_treasure(&self) -> Option<Cell> {
        match self.candidates.len() {
            1 => self.candidates.first().copied(),
            _ => None,
        }
    }

    /// Cells that may still hold the Treasure, in `Cell` order.
    #[must_use]
    pub fn candidates(&self) -> &BTreeSet<Cell> {
        &self.candidates
    }

    /// Every certain Clue we hold.
    #[must_use]
    pub fn certain_clues(&self) -> &BTreeSet<Clue> {
        &self.certain_clues
    }

    /// The Islands we moored at, by id.
    #[must_use]
    pub fn islands(&self) -> &BTreeMap<IslandId, IslandRecord> {
        &self.islands
    }

    /// Our id.
    #[must_use]
    pub fn id(&self) -> ShipId {
        self.id
    }

    /// The rules of this game.
    #[must_use]
    pub fn params(&self) -> &Params {
        &self.params
    }

    /// The public map.
    #[must_use]
    pub fn map(&self) -> &M {
        &self.map
    }

    /// Seeds `wind_at`.
    #[must_use]
    pub fn weather_seed(&self) -> Seed {
        self.weather_seed
    }

    /// The last round we were told about (0 before the first).
    #[must_use]
    pub fn round(&self) -> Round {
        self.round
    }

    /// Our cell.
    #[must_use]
    pub fn position(&self) -> Cell {
        self.position
    }

    /// Our remaining hull.
    #[must_use]
    pub fn hull(&self) -> u32 {
        self.hull
    }

    /// The Island we are moored at, if any.
    #[must_use]
    pub fn moored_at(&self) -> Option<IslandId> {
        self.moored_at
    }
}

/// Every cell that may hold the Treasure by the map rules alone (main.md §2.3 step 7): clear water,
/// not adjacent to land, not a corner nor adjacent to one.
fn initial_candidates<M: Map>(map: &M) -> BTreeSet<Cell> {
    let corners = map.corners();
    map.clear_cells()
        .filter(|&cell| !cell.neighbours().into_iter().any(|n| map.is_land(n)))
        .filter(|&cell| corners.iter().all(|&corner| cell.distance(corner) > 1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ap_2026_common_code::clues::{Axis, Bound};
    use proptest::prelude::*;

    const RADIUS: u32 = 5;
    const ORIGIN: Cell = Cell { q: 0, r: 0 };

    /// A radius-`RADIUS` sea of clear water, except for the cells in `special`.
    fn sea(special: &[(Cell, Terrain)]) -> DefaultMap {
        let special: BTreeMap<Cell, Terrain> = special.iter().copied().collect();
        let cells = ORIGIN
            .disc(RADIUS)
            .map(|cell| (cell, special.get(&cell).copied().unwrap_or(Terrain::Clear)));
        DefaultMap::try_new(RADIUS, cells).expect("the disc is a complete map")
    }

    #[test]
    fn open_sea_excludes_only_corners_and_their_neighbours() {
        let map = sea(&[]);
        let candidates = initial_candidates(&map);

        for corner in map.corners() {
            for cell in corner.disc(1) {
                assert!(!candidates.contains(&cell), "{cell:?} is on or next to a corner");
            }
        }
        // 91 cells, minus 6 corners with 3 neighbours each inside the map.
        assert_eq!(candidates.len(), 91 - 6 * 4);
    }

    #[test]
    fn rock_is_excluded_but_its_neighbours_are_not() {
        let candidates = initial_candidates(&sea(&[(ORIGIN, Terrain::Rock)]));

        assert!(!candidates.contains(&ORIGIN));
        for neighbour in ORIGIN.neighbours() {
            assert!(candidates.contains(&neighbour));
        }
    }

    #[test]
    fn land_and_the_cells_next_to_it_are_excluded() {
        for land in [Terrain::Island(IslandId(0)), Terrain::Cliff] {
            let candidates = initial_candidates(&sea(&[(ORIGIN, land)]));

            for cell in ORIGIN.disc(1) {
                assert!(!candidates.contains(&cell), "{cell:?} is on or next to {land:?}");
            }
            for cell in ORIGIN.ring(2) {
                assert!(candidates.contains(&cell), "{cell:?} is two steps from {land:?}");
            }
        }
    }

    #[test]
    fn sea_without_clear_water_has_no_candidates() {
        let rocks: Vec<_> = ORIGIN.disc(RADIUS).map(|cell| (cell, Terrain::Rock)).collect();

        assert!(initial_candidates(&sea(&rocks)).is_empty());
    }

    fn terrain() -> impl Strategy<Value = Terrain> {
        prop_oneof![
            6 => Just(Terrain::Clear),
            1 => Just(Terrain::Rock),
            1 => Just(Terrain::Cliff),
            1 => Just(Terrain::Island(IslandId(0))),
        ]
    }

    fn random_sea() -> impl Strategy<Value = DefaultMap> {
        (2..=8_u32).prop_flat_map(|radius| {
            let cells: Vec<Cell> = ORIGIN.disc(radius).collect();
            prop::collection::vec(terrain(), cells.len()).prop_map(move |terrains| {
                DefaultMap::try_new(radius, cells.iter().copied().zip(terrains)).expect("the disc is a complete map")
            })
        })
    }

    proptest! {
        #[test]
        fn candidate_if_and_only_if_no_rule_is_broken(map in random_sea()) {
            let candidates = initial_candidates(&map);

            for cell in ORIGIN.disc(map.radius()) {
                let clear = map.terrain(cell) == Some(Terrain::Clear);
                let by_land = cell.neighbours().into_iter().any(|n| map.is_land(n));
                let by_corner = map.corners().into_iter().any(|c| c.disc(1).any(|n| n == cell));

                prop_assert_eq!(
                    candidates.contains(&cell),
                    clear && !by_land && !by_corner,
                    "wrong answer for {:?}", cell
                );
            }
            prop_assert!(candidates.iter().all(|&cell| map.contains(cell)));
        }
    }

    const SEED: Seed = 7;

    fn new_state() -> ShipState {
        ShipState::new(ShipId(0), Params::default(), sea(&[]), SEED).expect("valid setup")
    }

    fn status(position: Cell, hull: u32, moored_at: Option<IslandId>) -> OwnStatus {
        OwnStatus {
            position,
            hull,
            moored_at,
        }
    }

    #[test]
    fn new_places_each_ship_on_its_corner() {
        let map = sea(&[]);
        for (id, corner) in ShipId::ALL.into_iter().zip(map.corners()) {
            let state = ShipState::new(id, Params::default(), map.clone(), SEED).expect("valid id");

            assert_eq!(state.id(), id);
            assert_eq!(state.position(), corner);
        }
    }

    #[test]
    fn new_takes_its_initial_values_from_the_arguments() {
        let params = Params::default().with_hull_strength(9);
        let map = sea(&[(ORIGIN, Terrain::Rock)]);
        let state = ShipState::new(ShipId(0), params, map.clone(), SEED).expect("valid setup");

        assert_eq!(state.params(), &params);
        assert_eq!(state.map(), &map);
        assert_eq!(state.weather_seed(), SEED);
        assert_eq!(state.hull(), 9);
        assert_eq!(state.round(), 0);
        assert_eq!(state.moored_at(), None);
        assert!(state.islands().is_empty());
        assert!(state.certain_clues().is_empty());
        assert_eq!(state.candidates(), &initial_candidates(&map));
    }

    #[test]
    fn new_rejects_an_id_without_a_corner() {
        for id in [ShipId(6), ShipId(u8::MAX)] {
            let result = ShipState::new(id, Params::default(), sea(&[]), SEED);

            assert!(matches!(result, Err(StateError::InvalidShipId(got)) if got == id));
        }
    }

    #[test]
    fn new_rejects_a_map_without_candidates() {
        let rocks: Vec<_> = ORIGIN.disc(RADIUS).map(|cell| (cell, Terrain::Rock)).collect();
        let result = ShipState::new(ShipId(0), Params::default(), sea(&rocks), SEED);

        assert!(matches!(result, Err(StateError::NoCandidates)));
    }

    #[test]
    fn update_copies_the_view() {
        let mut state = new_state();
        let island = IslandId(2);

        assert_eq!(state.update(4, status(ORIGIN, 1, Some(island))), Ok(()));

        assert_eq!(state.round(), 4);
        assert_eq!(state.position(), ORIGIN);
        assert_eq!(state.hull(), 1);
        assert_eq!(state.moored_at(), Some(island));
    }

    #[test]
    fn update_records_a_visit_only_when_moored() {
        let mut state = new_state();

        assert_eq!(state.update(1, status(ORIGIN, 3, None)), Ok(()));
        assert!(state.islands().is_empty());

        assert_eq!(state.update(2, status(ORIGIN, 3, Some(IslandId(2)))), Ok(()));
        assert_eq!(state.islands().len(), 1);
        assert_eq!(state.islands().get(&IslandId(2)), Some(&IslandRecord::default()));
    }

    #[test]
    fn update_keeps_the_record_when_leaving_and_coming_back() {
        let mut state = new_state();
        let island = IslandId(2);
        assert_eq!(state.update(1, status(ORIGIN, 3, Some(island))), Ok(()));
        state.islands.get_mut(&island).expect("visited").full_strength = true;

        assert_eq!(state.update(2, status(ORIGIN, 3, None)), Ok(()));
        assert_eq!(state.moored_at(), None);
        assert!(state.islands()[&island].full_strength);

        assert_eq!(state.update(3, status(ORIGIN, 3, Some(island))), Ok(()));
        assert!(state.islands()[&island].full_strength);
    }

    #[test]
    fn update_accepts_the_current_round_again() {
        let mut state = new_state();
        assert_eq!(state.update(5, status(ORIGIN, 3, None)), Ok(()));

        assert_eq!(state.update(5, status(ORIGIN, 2, None)), Ok(()));

        assert_eq!(state.hull(), 2);
    }

    #[test]
    fn update_rejects_an_older_round_and_changes_nothing() {
        let mut state = new_state();
        assert_eq!(state.update(5, status(ORIGIN, 3, None)), Ok(()));
        let position = Cell { q: 1, r: 0 };

        let result = state.update(4, status(position, 1, Some(IslandId(2))));

        assert_eq!(result, Err(StateError::StaleRound { current: 5, got: 4 }));
        assert_eq!(state.round(), 5);
        assert_eq!(state.position(), ORIGIN);
        assert_eq!(state.hull(), 3);
        assert_eq!(state.moored_at(), None);
        assert!(state.islands().is_empty());
    }

    /// The Clue that holds for `cell` alone, among the cells of the sea.
    fn only(cell: Cell) -> Clue {
        Clue::Within {
            centre: cell,
            radius: 0,
        }
    }

    #[test]
    fn add_clue_keeps_exactly_the_cells_where_the_clue_holds() {
        let mut state = new_state();
        let clue = Clue::Within {
            centre: ORIGIN,
            radius: 1,
        };

        assert_eq!(state.add_clue(clue), Ok(()));

        let expected: BTreeSet<Cell> = ORIGIN.disc(1).collect();
        assert_eq!(state.candidates(), &expected);
        assert_eq!(state.certain_clues(), &BTreeSet::from([clue]));
    }

    #[test]
    fn add_clue_twice_changes_nothing_the_second_time() {
        let mut state = new_state();
        let clue = Clue::Beyond {
            centre: ORIGIN,
            radius: 2,
        };
        assert_eq!(state.add_clue(clue), Ok(()));
        let after_first = state.candidates().clone();

        assert_eq!(state.add_clue(clue), Ok(()));

        assert_eq!(state.candidates(), &after_first);
        assert_eq!(state.certain_clues().len(), 1);
    }

    #[test]
    fn add_clue_rejects_a_contradiction_and_changes_nothing() {
        let mut state = new_state();
        assert_eq!(state.add_clue(only(ORIGIN)), Ok(()));
        let candidates = state.candidates().clone();
        let clues = state.certain_clues().clone();

        let result = state.add_clue(only(Cell { q: 1, r: 0 }));

        assert_eq!(result, Err(StateError::Contradiction));
        assert_eq!(state.candidates(), &candidates);
        assert_eq!(state.certain_clues(), &clues);
    }

    #[test]
    fn treasure_is_unsolved_while_several_cells_remain() {
        let mut state = new_state();
        assert_eq!(state.solved_treasure(), None);

        let two_or_more = Clue::Within {
            centre: ORIGIN,
            radius: 1,
        };
        assert_eq!(state.add_clue(two_or_more), Ok(()));

        assert_eq!(state.solved_treasure(), None);
    }

    #[test]
    fn treasure_is_solved_when_one_cell_remains() {
        let mut state = new_state();
        let treasure = Cell { q: 1, r: -1 };

        assert_eq!(state.add_clue(only(treasure)), Ok(()));

        assert_eq!(state.solved_treasure(), Some(treasure));
    }

    fn cell_in_sea() -> impl Strategy<Value = Cell> {
        prop::sample::select(ORIGIN.disc(RADIUS).collect::<Vec<_>>())
    }

    fn any_clue() -> impl Strategy<Value = Clue> {
        let reach = RADIUS.cast_signed();
        let axis = prop_oneof![Just(Axis::Q), Just(Axis::R), Just(Axis::S)];
        let bound = prop_oneof![
            (-reach..=reach).prop_map(Bound::AtLeast),
            (-reach..=reach).prop_map(Bound::AtMost),
        ];
        prop_oneof![
            (cell_in_sea(), 0..=2 * RADIUS).prop_map(|(centre, radius)| Clue::Within { centre, radius }),
            (cell_in_sea(), 0..=2 * RADIUS).prop_map(|(centre, radius)| Clue::Beyond { centre, radius }),
            (axis, bound).prop_map(|(axis, bound)| Clue::HalfPlane { axis, bound }),
            (cell_in_sea(), cell_in_sea()).prop_map(|(a, b)| Clue::Nearer { a, b }),
        ]
    }

    /// A Treasure cell of the open sea, with Clues that are all true of it.
    fn treasure_and_true_clues() -> impl Strategy<Value = (Cell, Vec<Clue>)> {
        let cells: Vec<Cell> = initial_candidates(&sea(&[])).into_iter().collect();
        (prop::sample::select(cells), prop::collection::vec(any_clue(), 0..40)).prop_map(|(treasure, mut clues)| {
            clues.retain(|clue| clue.holds(treasure));
            (treasure, clues)
        })
    }

    proptest! {
        #[test]
        fn true_clues_never_rule_out_the_treasure((treasure, clues) in treasure_and_true_clues()) {
            let mut state = new_state();

            for clue in clues {
                prop_assert_eq!(state.add_clue(clue), Ok(()));
                prop_assert!(state.candidates().contains(&treasure));
                prop_assert!(state.solved_treasure().is_none_or(|cell| cell == treasure));
            }
        }

        #[test]
        fn order_of_true_clues_does_not_matter(
            (clues, shuffled) in treasure_and_true_clues()
                .prop_flat_map(|(_, clues)| (Just(clues.clone()), Just(clues).prop_shuffle()))
        ) {
            let mut first = new_state();
            let mut second = new_state();

            for clue in clues {
                prop_assert_eq!(first.add_clue(clue), Ok(()));
            }
            for clue in shuffled {
                prop_assert_eq!(second.add_clue(clue), Ok(()));
            }

            prop_assert_eq!(first.candidates(), second.candidates());
            prop_assert_eq!(first.certain_clues(), second.certain_clues());
        }
    }

    const ISLAND: IslandId = IslandId(2);

    /// A state on a sea whose only land is `ISLAND`, in the centre.
    fn state_with_island() -> ShipState {
        let map = sea(&[(ORIGIN, Terrain::Island(ISLAND))]);
        ShipState::new(ShipId(0), Params::default(), map, SEED).expect("valid setup")
    }

    fn beyond(radius: u32) -> Clue {
        Clue::Beyond { centre: ORIGIN, radius }
    }

    #[test]
    fn record_island_clue_stores_the_clue_and_filters() {
        let mut state = state_with_island();

        assert_eq!(state.record_island_clue(ISLAND, beyond(2)), Ok(()));

        assert_eq!(state.islands()[&ISLAND].clues, BTreeSet::from([beyond(2)]));
        assert!(!state.islands()[&ISLAND].full_strength);
        assert_eq!(state.certain_clues(), &BTreeSet::from([beyond(2)]));
        assert!(state.candidates().iter().all(|&cell| beyond(2).holds(cell)));
    }

    #[test]
    fn record_island_clue_keeps_every_clue_of_an_island() {
        let mut state = state_with_island();

        assert_eq!(state.record_island_clue(ISLAND, beyond(2)), Ok(()));
        assert_eq!(state.record_island_clue(ISLAND, beyond(3)), Ok(()));

        assert_eq!(state.islands()[&ISLAND].clues, BTreeSet::from([beyond(2), beyond(3)]));
    }

    #[test]
    fn record_island_clue_keeps_the_existing_record() {
        let mut state = state_with_island();
        state.islands.entry(ISLAND).or_default().full_strength = true;

        assert_eq!(state.record_island_clue(ISLAND, beyond(2)), Ok(()));

        assert!(state.islands()[&ISLAND].full_strength);
    }

    #[test]
    fn record_island_clue_rejects_an_unknown_island_and_changes_nothing() {
        let mut state = state_with_island();
        let candidates = state.candidates().clone();
        let unknown = IslandId(7);

        let result = state.record_island_clue(unknown, beyond(2));

        assert_eq!(result, Err(StateError::UnknownIsland(unknown)));
        assert_eq!(state.candidates(), &candidates);
        assert!(state.certain_clues().is_empty());
        assert!(state.islands().is_empty());
    }

    #[test]
    fn record_island_clue_records_nothing_on_a_contradiction() {
        let mut state = state_with_island();
        let candidates = state.candidates().clone();

        // The Treasure cannot be on the Island itself.
        let result = state.record_island_clue(ISLAND, only(ORIGIN));

        assert_eq!(result, Err(StateError::Contradiction));
        assert_eq!(state.candidates(), &candidates);
        assert!(state.certain_clues().is_empty());
        assert!(state.islands().is_empty());
    }

    #[test]
    fn eliminate_declared_removes_only_that_cell() {
        let mut state = new_state();
        let mut expected = state.candidates().clone();
        assert!(expected.remove(&ORIGIN));

        assert_eq!(state.eliminate_declared(ORIGIN), Ok(()));

        assert_eq!(state.candidates(), &expected);
        assert!(state.certain_clues().is_empty());
    }

    #[test]
    fn eliminate_declared_ignores_a_cell_that_is_not_a_candidate() {
        let mut state = new_state();
        let corner = state.position();
        let off_map = Cell {
            q: RADIUS.cast_signed() + 1,
            r: 0,
        };
        let candidates = state.candidates().clone();

        for cell in [corner, off_map] {
            assert_eq!(state.eliminate_declared(cell), Ok(()));
        }

        assert_eq!(state.candidates(), &candidates);
    }

    #[test]
    fn eliminate_declared_refuses_the_last_candidate() {
        let mut state = new_state();
        assert_eq!(state.add_clue(only(ORIGIN)), Ok(()));

        let result = state.eliminate_declared(ORIGIN);

        assert_eq!(result, Err(StateError::Contradiction));
        assert_eq!(state.solved_treasure(), Some(ORIGIN));
    }

    #[test]
    fn eliminate_declared_can_solve_the_treasure() {
        let mut state = new_state();
        let other = Cell { q: 1, r: 0 };
        let two_cells = Clue::Within {
            centre: ORIGIN,
            radius: 1,
        };
        assert_eq!(state.add_clue(two_cells), Ok(()));

        for cell in ORIGIN.disc(1).filter(|&cell| cell != other) {
            assert_eq!(state.solved_treasure(), None);
            assert_eq!(state.eliminate_declared(cell), Ok(()));
        }

        assert_eq!(state.solved_treasure(), Some(other));
    }

    #[test]
    fn mark_full_strength_after_a_clue_changes_only_the_flag() {
        let mut state = state_with_island();
        assert_eq!(state.record_island_clue(ISLAND, beyond(2)), Ok(()));
        let candidates = state.candidates().clone();

        assert_eq!(state.mark_full_strength(ISLAND), Ok(()));

        assert!(state.islands()[&ISLAND].full_strength);
        assert_eq!(state.islands()[&ISLAND].clues, BTreeSet::from([beyond(2)]));
        assert_eq!(state.candidates(), &candidates);
    }

    #[test]
    fn mark_full_strength_twice_changes_nothing_the_second_time() {
        let mut state = state_with_island();
        assert_eq!(state.record_island_clue(ISLAND, beyond(2)), Ok(()));
        assert_eq!(state.mark_full_strength(ISLAND), Ok(()));
        let islands = state.islands().clone();

        assert_eq!(state.mark_full_strength(ISLAND), Ok(()));

        assert_eq!(state.islands(), &islands);
    }

    #[test]
    fn mark_full_strength_rejects_a_visited_island_without_clues() {
        let mut state = state_with_island();
        assert_eq!(state.update(1, status(ORIGIN, 3, Some(ISLAND))), Ok(()));

        let result = state.mark_full_strength(ISLAND);

        assert_eq!(result, Err(StateError::NoClueFromIsland(ISLAND)));
        assert_eq!(state.islands()[&ISLAND], IslandRecord::default());
    }

    #[test]
    fn mark_full_strength_does_not_record_a_never_visited_island() {
        let mut state = state_with_island();

        let result = state.mark_full_strength(ISLAND);

        assert_eq!(result, Err(StateError::NoClueFromIsland(ISLAND)));
        assert!(state.islands().is_empty());
    }

    #[test]
    fn mark_full_strength_rejects_an_unknown_island() {
        let mut state = state_with_island();
        let unknown = IslandId(7);

        let result = state.mark_full_strength(unknown);

        assert_eq!(result, Err(StateError::UnknownIsland(unknown)));
        assert!(state.islands().is_empty());
    }
}
