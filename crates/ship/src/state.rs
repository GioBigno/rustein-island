//! What the Ship knows: its own status, the Islands it visited and the cells that may hold the Treasure.
//!
//! Only *certain* Clues (given to us by an Island) go through [`ShipState::add_clue`]. Clues from
//! other Ships or inherited by sinking one are not handled here (main.md §3.2, §5.6).

use std::collections::{BTreeMap, BTreeSet};

use ap_2026_common_code::clues::Clue;
use ap_2026_common_code::geometry::{Cell, DefaultMap, Map};
use ap_2026_common_code::shared::{IslandId, Params, Round, Seed, ShipId};

/// Errors returned by [`ShipState`]. Nothing in this module panics.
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
    /// [`StateError::InvalidShipId`] if `id` does not name a corner of `map`.
    /// [`StateError::NoCandidates`] if no cell of `map` could hold the Treasure.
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
    /// # Errors
    ///
    /// [`StateError::Contradiction`] if no candidate would survive; the state is left unchanged.
    pub fn add_clue(&mut self, clue: Clue) -> Result<(), StateError> {
        todo!()
    }

    /// Records a Clue given by `island` and applies it with [`Self::add_clue`].
    ///
    /// # Errors
    ///
    /// The same as [`Self::add_clue`]; on error nothing is recorded.
    pub fn record_island_clue(&mut self, island: IslandId, clue: Clue) -> Result<(), StateError> {
        todo!()
    }

    /// Marks that `island` has nothing more to offer us, so we hold its Clue at full strength.
    ///
    /// TODO: call it from the adapter once the `Island` trait says how this is signalled.
    pub fn mark_full_strength(&mut self, island: IslandId) {
        todo!()
    }

    /// Removes `cell` after a `Declare` on it was announced and the game went on (main.md §6.6).
    ///
    /// # Errors
    ///
    /// [`StateError::Contradiction`] if `cell` is the last candidate; the state is left unchanged.
    pub fn eliminate_declared(&mut self, cell: Cell) -> Result<(), StateError> {
        todo!()
    }

    /// The Treasure's cell, once exactly one candidate is left.
    #[must_use]
    pub fn solved_treasure(&self) -> Option<Cell> {
        todo!()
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
    use ap_2026_common_code::geometry::Terrain;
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
}
