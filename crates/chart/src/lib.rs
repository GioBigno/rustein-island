#![deny(unsafe_code)]
#![deny(clippy::pedantic)]
#![allow(clippy::assert_is_empty)]

use ap_2026_common_code::clues::{Axis, Bound, Clue};
use ap_2026_common_code::geometry::{Cell, DefaultMap, Map, Terrain};
use ap_2026_common_code::shared::{IslandId, Params, Round, Seed, ShipId};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, RngExt, SeedableRng};
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::VecDeque;

use crate::GenError::InvalidParams;

//TODO replace this with the common code one when available
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenError {
    InvalidParams(&'static str),
    ExhaustedAttempts,
}

const MAX_GENERATION_ATTEMPTS: u8 = 20;
const MIN_ISLAND_COUNT: u8 = 3;
const MIN_ISLAND_SIZE: u8 = 1;
const MAX_ISLAND_SIZE: u8 = 3;
const MIN_ARCHIPELAGO_RADIUS: u32 = 3;
const RESERVED_CORNER_CELLS: u32 = 24; // 4 cells at every corner

//TODO use Chart trait when available
/// Authoritative, deterministic game engine for an Archipelago match.
///
/// A `Chart` owns the generated map and exposes only the derived weather seed,
/// ensuring that information given to Ships reveals nothing about the hidden world state.
pub struct Chart {
    map: DefaultMap,
    weather_seed: Seed,
    #[allow(dead_code)]
    treasure_cell: Cell,
    #[allow(dead_code)]
    clues: BTreeMap<IslandId, Clue>,
    params: Params,
    round: Round,
    #[allow(dead_code)]
    ships: BTreeMap<ShipId, ShipState>,
    //fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection>;

    //fn apply(&mut self, action: Self::ValidatedAction) -> Vec<Report>;

    //fn advance_round(&mut self) -> Vec<Report>;

    //fn view_for(&self, ship: ShipId) -> Option<ShipView>;

    //fn spectator_view(&self) -> SpectatorView;

    //fn outcome(&self) -> Option<Outcome>;
}

struct GeneratedWorld {
    map: DefaultMap,
    treasure: Cell,
    clues: BTreeMap<IslandId, Clue>,
}

#[derive(Clone, Copy)]
enum ClueKind {
    Within,
    Beyond,
    HalfPlane,
    Nearer,
}

#[allow(dead_code)]
struct ShipState {
    position: Cell,
    hull: u32,
    clues: BTreeSet<Clue>,
}

impl ShipState {
    fn new(position: Cell, hull: u32) -> Self {
        Self {
            position,
            hull,
            clues: BTreeSet::new(),
        }
    }
}

impl Chart {
    /// Generates a new [`Chart`] deterministically from a game `seed` and `params`.
    ///
    /// Given the same `seed` and `params`, this function always produces the same
    /// map, treasure cell, island clues, and weather seed. It derives two independent
    /// seeds so that [`Chart::weather_seed`] reveals nothing about map generation.
    ///
    /// On success, the generated world guarantees:
    /// - Clear water is connected and all six corner spawn zones are clear.
    /// - The hidden treasure lies on clear water, away from land and corner spawn zones.
    /// - Each island holds one true [`Clue`] (soundness), and the intersection of all
    ///   island clues over water cells uniquely identifies the treasure (sufficiency).
    ///
    /// # Errors
    ///
    /// Returns:
    /// - [`GenError::InvalidParams`] if `params` violates any game or geometric invariant.
    /// - [`GenError::ExhaustedAttempts`] if a valid, solvable Archipelago cannot be
    ///   constructed within `MAX_GENERATION_ATTEMPTS` attempts.
    pub fn generate(seed: Seed, params: &Params) -> Result<Self, GenError> {
        Self::validate_params(params)?;

        let (map_seed, weather_seed) = Self::derive_seeds(seed);
        let reserved_corners = Self::reserved_corners_for_radius(params.archipelago_radius);

        for attempt in 0..MAX_GENERATION_ATTEMPTS {
            let attempt_seed = map_seed.wrapping_add(u64::from(attempt));
            if let Some(world) = Self::generate_attempt(attempt_seed, params, &reserved_corners) {
                let ships = (0u8..)
                    .zip(world.map.corners())
                    .map(|(id, pos)| (ShipId(id), ShipState::new(pos, params.hull_strength)))
                    .collect();

                return Ok(Chart {
                    weather_seed,
                    map: world.map,
                    treasure_cell: world.treasure,
                    clues: world.clues,
                    params: *params,
                    round: 1,
                    ships,
                });
            }
        }

        Err(GenError::ExhaustedAttempts)
    }

    /// Returns the deterministic weather [`Seed`] for this game.
    ///
    /// This seed is derived independently from the map generation stream so that
    /// exposing it to Ships reveals nothing about the game seed or map layout.
    #[must_use]
    pub fn weather_seed(&self) -> Seed {
        self.weather_seed
    }

    /// Returns a shared reference to the Archipelago [`Map`].
    ///
    /// The returned map exposes only the public terrain layout
    /// and never changes over the course of the game.
    #[must_use]
    pub fn map(&self) -> &impl Map {
        &self.map
    }

    /// Returns the game [`Params`] for this match.
    ///
    /// The returned parameters are the validated configuration passed to
    /// [`Chart::generate`] and never change over the course of the game.
    #[must_use]
    pub fn params(&self) -> Params {
        self.params
    }

    /// Returns the current [`Round`] number.
    ///
    /// Starts at `1` when the chart is generated and never decreases.
    #[must_use]
    pub fn round(&self) -> Round {
        self.round
    }

    fn derive_seeds(game_seed: Seed) -> (Seed, Seed) {
        let mut rng = StdRng::seed_from_u64(game_seed);

        let map_seed = rng.next_u64();
        let weather_seed = rng.next_u64();

        (map_seed, weather_seed)
    }

    fn validate_params(params: &Params) -> Result<(), GenError> {
        if params.archipelago_radius < MIN_ARCHIPELAGO_RADIUS {
            return Err(InvalidParams("archipelago_radius must be at least 3"));
        }

        let Some(total_cells) = params
            .archipelago_radius
            .checked_add(1)
            .and_then(|n| n.checked_mul(params.archipelago_radius))
            .and_then(|n| n.checked_mul(3))
            .and_then(|n| n.checked_add(1))
        else {
            return Err(InvalidParams(
                "archipelago_radius is too large (cell count overflows u32)",
            ));
        };

        if params.archipelago_radius <= params.vision_range {
            return Err(InvalidParams("archipelago_radius must be greater than vision_range"));
        }

        if params.bombard_range > params.vision_range {
            return Err(InvalidParams(
                "bombard_range must be less than or equal to vision_range",
            ));
        }

        if params.island_count < MIN_ISLAND_COUNT {
            return Err(InvalidParams("island_count must be at least 3"));
        }

        if params.hull_strength < 1 {
            return Err(InvalidParams("hull_strength must be at least 1"));
        }

        if params.round_cap < 1 {
            return Err(InvalidParams("round_cap must be at least 1"));
        }

        if params.round_deadline_ms < 1 {
            return Err(InvalidParams("round_deadline_ms must be at least 1"));
        }

        let unreserved_cells = total_cells - RESERVED_CORNER_CELLS;
        let required_cells =
            u32::from(params.island_count) + u32::from(params.cliff_count) + u32::from(params.rock_count) + 1;

        if required_cells > unreserved_cells {
            return Err(InvalidParams(
                "not enough unreserved cells for islands, cliffs, rocks, and treasure",
            ));
        }

        Ok(())
    }

    fn is_clear_water_connected(sea: &BTreeMap<Cell, Terrain>) -> bool {
        let Some((&start_cell, _)) = sea.iter().find(|(_, terrain)| **terrain == Terrain::Clear) else {
            return false;
        };

        let mut visited: BTreeSet<Cell> = BTreeSet::new();
        let mut queue: VecDeque<Cell> = VecDeque::new();

        queue.push_back(start_cell);
        visited.insert(start_cell);

        while let Some(curr_cell) = queue.pop_front() {
            for neighbour in curr_cell.neighbours() {
                if sea.get(&neighbour) == Some(&Terrain::Clear) && visited.insert(neighbour) {
                    queue.push_back(neighbour);
                }
            }
        }

        let total_clear_cells = sea.values().filter(|t| **t == Terrain::Clear).count();
        visited.len() == total_clear_cells
    }

    fn select_treasure_cell(
        sea: &BTreeMap<Cell, Terrain>,
        reserved: &BTreeSet<Cell>,
        rng: &mut impl RngExt,
    ) -> Option<Cell> {
        let availables: Vec<Cell> = sea
            .iter()
            .filter(|&(cell, terrain)| {
                *terrain == Terrain::Clear
                    && !reserved.contains(cell)
                    && cell
                        .neighbours()
                        .iter()
                        .all(|neighbour| sea.get(neighbour).is_none_or(Terrain::is_water))
            })
            .map(|(&cell, _)| cell)
            .collect();

        if availables.is_empty() {
            return None;
        }

        Some(availables[rng.random_range(0..availables.len())])
    }

    fn reserved_corners_for_radius(radius: u32) -> BTreeSet<Cell> {
        let r = radius.cast_signed();
        let corners = [
            Cell { q: r, r: 0 },
            Cell { q: r, r: -r },
            Cell { q: 0, r: -r },
            Cell { q: -r, r: 0 },
            Cell { q: -r, r },
            Cell { q: 0, r },
        ];
        let mut reserved = BTreeSet::new();
        for corner in corners {
            reserved.insert(corner);
            for neighbour in corner.neighbours() {
                reserved.insert(neighbour);
            }
        }
        reserved
    }

    fn generate_attempt(seed: Seed, params: &Params, reserved_corners: &BTreeSet<Cell>) -> Option<GeneratedWorld> {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut sea: BTreeMap<Cell, Terrain> = (Cell { q: 0, r: 0 })
            .disc(params.archipelago_radius)
            .map(|cell| (cell, Terrain::Clear))
            .collect();
        let mut reserved = reserved_corners.clone();

        if !Self::insert_islands(&mut sea, &mut reserved, params.island_count, &mut rng) {
            return None;
        }
        if !Self::insert_terrain(&mut sea, &reserved, params.cliff_count, Terrain::Cliff, &mut rng) {
            return None;
        }
        if !Self::insert_terrain(&mut sea, reserved_corners, params.rock_count, Terrain::Rock, &mut rng) {
            return None;
        }
        if !Self::is_clear_water_connected(&sea) {
            return None;
        }

        let treasure = Self::select_treasure_cell(&sea, reserved_corners, &mut rng)?;
        let map = DefaultMap::try_new(params.archipelago_radius, sea).ok()?;

        let water_cells: Vec<Cell> = map.water_cells().collect();
        let landmarks = Self::collect_landmarks(&map);
        let target_pool = (usize::from(params.island_count) * 4).max(24);
        let max_slack = match params.island_count {
            ..=3 => 0,
            4..=5 => 1,
            _ => 2,
        };
        let pool = Self::build_clue_pool(&landmarks, &water_cells, treasure, target_pool, max_slack, &mut rng);
        let clues = Self::select_clues(&pool, &water_cells, params.island_count, &mut rng)?;

        if !Self::verify_solvability(&map, treasure, &clues, params.island_count) {
            return None;
        }

        Some(GeneratedWorld { map, treasure, clues })
    }

    fn insert_islands(
        sea: &mut BTreeMap<Cell, Terrain>,
        reserved: &mut BTreeSet<Cell>,
        island_count: u8,
        rng: &mut StdRng,
    ) -> bool {
        for i in 0..island_count {
            let availables: Vec<Cell> = sea
                .iter()
                .filter_map(|(&cell, &terrain)| {
                    (terrain == Terrain::Clear && !reserved.contains(&cell)).then_some(cell)
                })
                .collect();

            if availables.is_empty() {
                return false;
            }

            let start_cell = availables[rng.random_range(0..availables.len())];
            let island_size = rng.random_range(MIN_ISLAND_SIZE..=MAX_ISLAND_SIZE);

            let mut footprint = vec![start_cell];
            sea.insert(start_cell, Terrain::Island(IslandId(i)));

            while footprint.len() < usize::from(island_size) {
                let candidates: Vec<Cell> = footprint
                    .iter()
                    .flat_map(|land| land.neighbours())
                    .filter(|neighbour| {
                        !reserved.contains(neighbour)
                            && !footprint.contains(neighbour)
                            && sea.get(neighbour) == Some(&Terrain::Clear)
                    })
                    .collect::<BTreeSet<Cell>>()
                    .into_iter()
                    .collect();

                if candidates.is_empty() {
                    break;
                }

                let next = candidates[rng.random_range(0..candidates.len())];
                sea.insert(next, Terrain::Island(IslandId(i)));
                footprint.push(next);
            }

            for cell in footprint {
                reserved.insert(cell);
                for neighbour in cell.neighbours() {
                    reserved.insert(neighbour);
                }
            }
        }

        true
    }

    fn insert_terrain(
        sea: &mut BTreeMap<Cell, Terrain>,
        reserved: &BTreeSet<Cell>,
        count: u16,
        terrain: Terrain,
        rng: &mut StdRng,
    ) -> bool {
        let mut availables: Vec<Cell> = sea
            .iter()
            .filter_map(|(&cell, &cell_terrain)| {
                (cell_terrain == Terrain::Clear && !reserved.contains(&cell)).then_some(cell)
            })
            .collect();

        if availables.len() < usize::from(count) {
            return false;
        }

        availables.shuffle(rng);
        for cell in availables.into_iter().take(usize::from(count)) {
            sea.insert(cell, terrain);
        }

        true
    }

    fn generate_clue(
        kind: ClueKind,
        landmarks: &[Cell],
        treasure: Cell,
        max_slack: u32,
        rng: &mut StdRng,
    ) -> Option<Clue> {
        match kind {
            ClueKind::Within => {
                if landmarks.is_empty() {
                    return None;
                }
                let centre = landmarks[rng.random_range(0..landmarks.len())];
                let radius = centre
                    .distance(treasure)
                    .saturating_add(rng.random_range(0..=max_slack));
                Some(Clue::Within { centre, radius })
            }
            ClueKind::Beyond => {
                if landmarks.is_empty() {
                    return None;
                }
                let centre = landmarks[rng.random_range(0..landmarks.len())];
                let radius = centre
                    .distance(treasure)
                    .checked_sub(1)?
                    .saturating_sub(rng.random_range(0..=max_slack));
                Some(Clue::Beyond { centre, radius })
            }
            ClueKind::HalfPlane => {
                let (axis, coord) = match rng.random_range(0u8..3) {
                    0 => (Axis::Q, treasure.q),
                    1 => (Axis::R, treasure.r),
                    _ => (Axis::S, treasure.s()),
                };

                let bound = if rng.random_bool(0.5) {
                    Bound::AtMost(coord.saturating_add(rng.random_range(0..=max_slack).cast_signed()))
                } else {
                    Bound::AtLeast(coord.saturating_sub(rng.random_range(0..=max_slack).cast_signed()))
                };

                Some(Clue::HalfPlane { axis, bound })
            }
            ClueKind::Nearer => {
                if landmarks.len() < 2 {
                    return None;
                }

                let (l1, l2) = (
                    landmarks[rng.random_range(0..landmarks.len())],
                    landmarks[rng.random_range(0..landmarks.len())],
                );

                match l1.distance(treasure).cmp(&l2.distance(treasure)) {
                    std::cmp::Ordering::Less => Some(Clue::Nearer { a: l1, b: l2 }),
                    std::cmp::Ordering::Greater => Some(Clue::Nearer { a: l2, b: l1 }),
                    std::cmp::Ordering::Equal => None,
                }
            }
        }
    }

    fn collect_landmarks(map: &DefaultMap) -> Vec<Cell> {
        let mut ret: Vec<Cell> = Vec::new();
        let mut islands: BTreeMap<IslandId, Cell> = BTreeMap::new();

        for cell in (Cell { q: 0, r: 0 }).disc(map.radius()) {
            if let Some(t) = map.terrain(cell) {
                match t {
                    Terrain::Island(id) => {
                        islands.entry(id).or_insert(cell);
                    }
                    Terrain::Cliff => {
                        ret.push(cell);
                    }
                    _ => {}
                }
            }
        }
        ret.extend(islands.into_values());
        ret.extend(map.corners());

        ret
    }

    fn build_clue_pool(
        landmarks: &[Cell],
        water_cells: &[Cell],
        treasure: Cell,
        target_size: usize,
        max_slack: u32,
        rng: &mut StdRng,
    ) -> Vec<Clue> {
        let mut pool: BTreeSet<Clue> = BTreeSet::new();

        let mut attempts = 0;
        while pool.len() < target_size && attempts < target_size.saturating_mul(4) {
            let kind = match rng.random_range(0u8..4) {
                0 => ClueKind::Beyond,
                1 => ClueKind::HalfPlane,
                2 => ClueKind::Nearer,
                _ => ClueKind::Within,
            };

            if let Some(clue) = Self::generate_clue(kind, landmarks, treasure, max_slack, rng) {
                let matches = water_cells.iter().filter(|&&c| clue.holds(c)).count();
                if matches > 1 && matches < water_cells.len() {
                    pool.insert(clue);
                }
            }

            attempts += 1;
        }

        pool.into_iter().collect()
    }

    fn select_clues(
        pool: &[Clue],
        water_cells: &[Cell],
        island_count: u8,
        rng: &mut StdRng,
    ) -> Option<BTreeMap<IslandId, Clue>> {
        if pool.len() < usize::from(island_count) {
            return None;
        }

        let mut remaining_cells: Vec<Cell> = water_cells.to_vec();
        let mut available_clues: Vec<Clue> = pool.to_vec();
        available_clues.shuffle(rng);
        let mut selected_clues: Vec<Clue> = Vec::with_capacity(usize::from(island_count));

        for _ in 0..island_count {
            let chosen_idx = if remaining_cells.len() == 1 {
                rng.random_range(0..available_clues.len())
            } else {
                available_clues
                    .iter()
                    .enumerate()
                    .map(|(idx, clue)| {
                        let eliminated = remaining_cells.iter().filter(|&&c| !clue.holds(c)).count();
                        (idx, eliminated)
                    })
                    .filter(|&(_, eliminated)| eliminated > 0)
                    .max_by_key(|&(_, eliminated)| eliminated)?
                    .0
            };

            let clue = available_clues.remove(chosen_idx);
            remaining_cells.retain(|&c| clue.holds(c));
            selected_clues.push(clue);
        }

        if remaining_cells.len() != 1 {
            return None;
        }

        selected_clues.shuffle(rng);

        let ids = (0..island_count).map(IslandId);
        Some(ids.zip(selected_clues).collect())
    }

    fn verify_solvability(
        map: &DefaultMap,
        treasure: Cell,
        clues: &BTreeMap<IslandId, Clue>,
        island_count: u8,
    ) -> bool {
        //Exactly one clue per island
        if clues.len() != usize::from(island_count) || !(0..island_count).all(|i| clues.contains_key(&IslandId(i))) {
            return false;
        }

        //Soundness
        if !clues.values().all(|clue| clue.holds(treasure)) {
            return false;
        }

        //Sufficiency
        let surviving: Vec<Cell> = map
            .water_cells()
            .filter(|&cell| clues.values().all(|clue| clue.holds(cell)))
            .take(2)
            .collect();

        surviving == [treasure]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn assert_invalid_params(params: &Params) {
        let err = Chart::validate_params(params).expect_err("expected params validation to fail");
        let GenError::InvalidParams(msg) = err else {
            panic!("expected GenError::InvalidParams, got {err:?}");
        };
        assert!(!msg.is_empty(), "error message must be descriptive and non-empty");

        let gen_err = Chart::generate(42, params)
            .err()
            .expect("expected Chart::generate to fail on invalid params");
        assert_eq!(gen_err, err);
    }

    #[test]
    fn derive_seeds_is_deterministic() {
        for game_seed in [0, 1, 42, 123_456_789, u64::MAX] {
            let first = Chart::derive_seeds(game_seed);
            let second = Chart::derive_seeds(game_seed);
            assert_eq!(first, second);
        }
    }

    #[test]
    fn derive_seeds_produces_distinct_independent_seeds() {
        for game_seed in [0, 1, 42, 123_456_789, u64::MAX] {
            let (map_seed, weather_seed) = Chart::derive_seeds(game_seed);
            assert_ne!(map_seed, weather_seed);
            assert_ne!(map_seed, game_seed);
            assert_ne!(weather_seed, game_seed);
        }
    }

    #[test]
    fn derive_seeds_distinct_game_seeds_produce_distinct_outputs() {
        let game_seeds = [0, 1, 2, 42, 999_999, u64::MAX - 1, u64::MAX];
        let mut map_seeds = BTreeSet::new();
        let mut weather_seeds = BTreeSet::new();

        for game_seed in game_seeds {
            let (map_seed, weather_seed) = Chart::derive_seeds(game_seed);
            assert!(
                map_seeds.insert(map_seed),
                "duplicate map_seed for game_seed {game_seed}"
            );
            assert!(
                weather_seeds.insert(weather_seed),
                "duplicate weather_seed for game_seed {game_seed}"
            );
        }
    }

    #[test]
    fn validate_params_accepts_default() {
        assert_eq!(Chart::validate_params(&Params::default()), Ok(()));
    }

    #[test]
    fn validate_params_accepts_zero_cliffs_and_rocks() {
        let params = Params::default().with_cliff_count(0).with_rock_count(0);
        assert_eq!(Chart::validate_params(&params), Ok(()));
    }

    #[test]
    fn validate_params_accepts_minimum_valid_boundaries() {
        let params = Params::default()
            .with_archipelago_radius(3)
            .with_vision_range(2)
            .with_bombard_range(2)
            .with_island_count(3)
            .with_cliff_count(0)
            .with_rock_count(0)
            .with_hull_strength(1)
            .with_round_cap(1)
            .with_round_deadline_ms(1);
        assert_eq!(Chart::validate_params(&params), Ok(()));
    }

    #[test]
    fn validate_params_accepts_zero_vision_and_combat_values() {
        let params = Params::default()
            .with_archipelago_radius(3)
            .with_vision_range(0)
            .with_bombard_range(0)
            .with_bombard_damage(0)
            .with_island_count(3)
            .with_cliff_count(0)
            .with_rock_count(0);
        assert_eq!(Chart::validate_params(&params), Ok(()));
    }

    #[test]
    fn validate_params_accepts_exact_unreserved_cell_capacity() {
        // Radius 3 has 3 * 3 * 4 + 1 = 37 total cells and 24 reserved corner cells -> 13 unreserved cells.
        // 3 islands + 5 cliffs + 4 rocks + 1 treasure = 13 required cells.
        let params = Params::default()
            .with_archipelago_radius(3)
            .with_vision_range(2)
            .with_bombard_range(1)
            .with_island_count(3)
            .with_cliff_count(5)
            .with_rock_count(4);
        assert_eq!(Chart::validate_params(&params), Ok(()));
    }

    #[test]
    fn validate_params_rejects_radius_below_minimum() {
        for radius in 0..3 {
            let params = Params::default()
                .with_archipelago_radius(radius)
                .with_vision_range(0)
                .with_bombard_range(0)
                .with_island_count(3)
                .with_cliff_count(0)
                .with_rock_count(0);
            assert_invalid_params(&params);
        }
    }

    #[test]
    fn validate_params_rejects_overflowing_radius() {
        // 3 * 37_837 * 37_838 + 1 overflows u32.
        for radius in [37_837, u32::MAX] {
            let params = Params::default().with_archipelago_radius(radius);
            assert_invalid_params(&params);
        }
    }

    #[test]
    fn validate_params_rejects_radius_not_greater_than_vision_range() {
        let equal = Params::default().with_archipelago_radius(6).with_vision_range(6);
        assert_invalid_params(&equal);

        let smaller = Params::default().with_archipelago_radius(6).with_vision_range(7);
        assert_invalid_params(&smaller);
    }

    #[test]
    fn validate_params_rejects_bombard_range_exceeding_vision_range() {
        let params = Params::default().with_vision_range(4).with_bombard_range(5);
        assert_invalid_params(&params);
    }

    #[test]
    fn validate_params_rejects_island_count_below_minimum() {
        for island_count in 0..MIN_ISLAND_COUNT {
            let params = Params::default().with_island_count(island_count);
            assert_invalid_params(&params);
        }
    }

    #[test]
    fn validate_params_rejects_zero_hull_strength() {
        let params = Params::default().with_hull_strength(0);
        assert_invalid_params(&params);
    }

    #[test]
    fn validate_params_rejects_zero_round_cap() {
        let params = Params::default().with_round_cap(0);
        assert_invalid_params(&params);
    }

    #[test]
    fn validate_params_rejects_zero_round_deadline_ms() {
        let params = Params::default().with_round_deadline_ms(0);
        assert_invalid_params(&params);
    }

    #[test]
    fn validate_params_rejects_insufficient_unreserved_cells() {
        // Radius 3 has 13 unreserved cells; 3 + 5 + 5 + 1 = 14 required cells.
        let params = Params::default()
            .with_archipelago_radius(3)
            .with_vision_range(2)
            .with_bombard_range(1)
            .with_island_count(3)
            .with_cliff_count(5)
            .with_rock_count(5);
        assert_invalid_params(&params);
    }

    #[test]
    fn generate_returns_exhausted_attempts_when_placement_impossible() {
        // Passes validate_params (10 + 0 + 0 + 1 = 11 <= 13), but 10 non-adjacent islands
        // cannot fit into the 13 unreserved cells of a radius-3 map.
        let params = Params::default()
            .with_archipelago_radius(3)
            .with_vision_range(2)
            .with_bombard_range(1)
            .with_island_count(10)
            .with_cliff_count(0)
            .with_rock_count(0);
        assert_eq!(Chart::validate_params(&params), Ok(()));
        assert_eq!(Chart::generate(42, &params).err(), Some(GenError::ExhaustedAttempts));
    }

    fn clear_disc(radius: u32) -> BTreeMap<Cell, Terrain> {
        Cell { q: 0, r: 0 }
            .disc(radius)
            .map(|cell| (cell, Terrain::Clear))
            .collect()
    }

    #[test]
    fn is_clear_water_connected_accepts_all_clear_disc() {
        let sea = clear_disc(3);
        assert!(Chart::is_clear_water_connected(&sea));
    }

    #[test]
    fn is_clear_water_connected_accepts_single_clear_cell() {
        let mut sea = BTreeMap::new();
        sea.insert(Cell { q: 0, r: 0 }, Terrain::Clear);
        assert!(Chart::is_clear_water_connected(&sea));

        // Still connected when surrounded by impassable terrain with no other clear cells.
        for neighbour in (Cell { q: 0, r: 0 }).neighbours() {
            sea.insert(neighbour, Terrain::Rock);
        }
        assert!(Chart::is_clear_water_connected(&sea));
    }

    #[test]
    fn is_clear_water_connected_rejects_empty_and_no_clear_maps() {
        let empty: BTreeMap<Cell, Terrain> = BTreeMap::new();
        assert!(!Chart::is_clear_water_connected(&empty));

        let mut no_clear = BTreeMap::new();
        no_clear.insert(Cell { q: 0, r: 0 }, Terrain::Island(IslandId(0)));
        no_clear.insert(Cell { q: 1, r: 0 }, Terrain::Cliff);
        no_clear.insert(Cell { q: 0, r: 1 }, Terrain::Rock);
        assert!(!Chart::is_clear_water_connected(&no_clear));
    }

    #[test]
    fn is_clear_water_connected_accepts_map_with_non_blocking_obstacles() {
        let mut sea = clear_disc(3);
        sea.insert(Cell { q: 0, r: 0 }, Terrain::Island(IslandId(0)));
        sea.insert(Cell { q: 1, r: 0 }, Terrain::Island(IslandId(0)));
        sea.insert(Cell { q: -2, r: 1 }, Terrain::Cliff);
        sea.insert(Cell { q: 0, r: -1 }, Terrain::Rock);
        sea.insert(Cell { q: -1, r: 0 }, Terrain::Rock);
        assert!(Chart::is_clear_water_connected(&sea));
    }

    #[test]
    fn is_clear_water_connected_rejects_pocket_enclosed_by_rocks() {
        let mut sea = clear_disc(2);
        for neighbour in (Cell { q: 0, r: 0 }).neighbours() {
            sea.insert(neighbour, Terrain::Rock);
        }
        assert!(!Chart::is_clear_water_connected(&sea));
    }

    #[test]
    fn is_clear_water_connected_rejects_pocket_enclosed_by_land() {
        let mut sea = clear_disc(2);
        for (idx, neighbour) in (Cell { q: 0, r: 0 }).neighbours().into_iter().enumerate() {
            let terrain = if idx % 2 == 0 {
                Terrain::Island(IslandId(0))
            } else {
                Terrain::Cliff
            };
            sea.insert(neighbour, terrain);
        }
        assert!(!Chart::is_clear_water_connected(&sea));
    }

    #[test]
    fn is_clear_water_connected_rejects_pocket_enclosed_by_mixed_rock_and_land() {
        let mut sea = clear_disc(2);
        let ring = [
            Terrain::Rock,
            Terrain::Cliff,
            Terrain::Island(IslandId(0)),
            Terrain::Rock,
            Terrain::Cliff,
            Terrain::Island(IslandId(1)),
        ];
        for (neighbour, terrain) in (Cell { q: 0, r: 0 }).neighbours().into_iter().zip(ring) {
            sea.insert(neighbour, terrain);
        }
        assert!(!Chart::is_clear_water_connected(&sea));
    }

    #[test]
    fn is_clear_water_connected_does_not_traverse_rock_or_land_bridges() {
        for blocker in [Terrain::Rock, Terrain::Cliff, Terrain::Island(IslandId(0))] {
            let mut sea = BTreeMap::new();
            sea.insert(Cell { q: -1, r: 0 }, Terrain::Clear);
            sea.insert(Cell { q: 0, r: 0 }, blocker);
            sea.insert(Cell { q: 1, r: 0 }, Terrain::Clear);
            assert!(
                !Chart::is_clear_water_connected(&sea),
                "clear cells must not connect through {blocker:?}"
            );
        }
    }

    #[test]
    fn is_clear_water_connected_rejects_disc_bisected_by_wall() {
        let mut sea = clear_disc(2);
        for q in -2..=2 {
            sea.insert(Cell { q, r: 0 }, Terrain::Rock);
        }
        assert!(!Chart::is_clear_water_connected(&sea));

        // Opening a single clear channel reconnects both halves.
        sea.insert(Cell { q: 0, r: 0 }, Terrain::Clear);
        assert!(Chart::is_clear_water_connected(&sea));
    }

    #[test]
    fn select_treasure_cell_picks_only_clear_water() {
        let target = Cell { q: 3, r: 0 };
        let mut sea = BTreeMap::new();
        sea.insert(Cell { q: 0, r: 0 }, Terrain::Island(IslandId(0)));
        sea.insert(Cell { q: 1, r: 0 }, Terrain::Cliff);
        sea.insert(Cell { q: 2, r: 0 }, Terrain::Rock);
        sea.insert(target, Terrain::Clear);

        let reserved = BTreeSet::new();
        for seed in 0..20 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert_eq!(Chart::select_treasure_cell(&sea, &reserved, &mut rng), Some(target));
        }
    }

    #[test]
    fn select_treasure_cell_excludes_reserved_corners_and_their_neighbours() {
        let sea = clear_disc(3);
        let reserved = Chart::reserved_corners_for_radius(3);

        for seed in 0..100 {
            let mut rng = StdRng::seed_from_u64(seed);
            let cell = Chart::select_treasure_cell(&sea, &reserved, &mut rng)
                .expect("radius-3 clear disc must have unreserved treasure candidates");
            assert!(
                !reserved.contains(&cell),
                "selected cell {cell:?} must not be a corner or adjacent to one"
            );
            assert_eq!(sea.get(&cell), Some(&Terrain::Clear));
        }
    }

    #[test]
    fn select_treasure_cell_excludes_cells_adjacent_to_island() {
        let mut sea = clear_disc(2);
        let island_cell = Cell { q: 0, r: 0 };
        sea.insert(island_cell, Terrain::Island(IslandId(0)));
        let forbidden: BTreeSet<Cell> = std::iter::once(island_cell).chain(island_cell.neighbours()).collect();

        let reserved = BTreeSet::new();
        for seed in 0..100 {
            let mut rng = StdRng::seed_from_u64(seed);
            let cell = Chart::select_treasure_cell(&sea, &reserved, &mut rng)
                .expect("outer ring cells should remain eligible");
            assert!(
                !forbidden.contains(&cell),
                "selected cell {cell:?} must not be on or adjacent to an island"
            );
        }
    }

    #[test]
    fn select_treasure_cell_excludes_cells_adjacent_to_cliff() {
        let mut sea = clear_disc(2);
        let cliff_cell = Cell { q: 0, r: 0 };
        sea.insert(cliff_cell, Terrain::Cliff);
        let forbidden: BTreeSet<Cell> = std::iter::once(cliff_cell).chain(cliff_cell.neighbours()).collect();

        let reserved = BTreeSet::new();
        for seed in 0..100 {
            let mut rng = StdRng::seed_from_u64(seed);
            let cell = Chart::select_treasure_cell(&sea, &reserved, &mut rng)
                .expect("outer ring cells should remain eligible");
            assert!(
                !forbidden.contains(&cell),
                "selected cell {cell:?} must not be on or adjacent to a cliff"
            );
        }
    }

    #[test]
    fn select_treasure_cell_allows_cells_adjacent_to_rock() {
        let origin = Cell { q: 0, r: 0 };
        let mut sea = BTreeMap::new();
        sea.insert(origin, Terrain::Clear);
        for neighbour in origin.neighbours() {
            sea.insert(neighbour, Terrain::Rock);
        }

        let reserved = BTreeSet::new();
        let mut rng = StdRng::seed_from_u64(42);
        assert_eq!(Chart::select_treasure_cell(&sea, &reserved, &mut rng), Some(origin));
    }

    #[test]
    fn select_treasure_cell_allows_non_corner_boundary_cells() {
        let mut sea = clear_disc(4);
        let reserved = Chart::reserved_corners_for_radius(4);
        // (2, 2) lies on the outer boundary of a radius-4 disc and is not adjacent to any corner.
        let boundary_cell = Cell { q: 2, r: 2 };
        assert!(!reserved.contains(&boundary_cell));
        assert!(boundary_cell.neighbours().iter().any(|n| !sea.contains_key(n)));

        // Turn every other cell into rock so boundary_cell is the sole clear candidate.
        for (&cell, terrain) in &mut sea {
            if cell != boundary_cell {
                *terrain = Terrain::Rock;
            }
        }

        let mut rng = StdRng::seed_from_u64(7);
        assert_eq!(
            Chart::select_treasure_cell(&sea, &reserved, &mut rng),
            Some(boundary_cell)
        );
    }

    #[test]
    fn select_treasure_cell_returns_none_when_no_candidates_exist() {
        let mut rng = StdRng::seed_from_u64(42);
        let empty_reserved = BTreeSet::new();

        // Empty sea.
        let empty_sea: BTreeMap<Cell, Terrain> = BTreeMap::new();
        assert_eq!(Chart::select_treasure_cell(&empty_sea, &empty_reserved, &mut rng), None);

        // All clear cells are reserved.
        let disc1 = clear_disc(1);
        let all_reserved: BTreeSet<Cell> = disc1.keys().copied().collect();
        assert_eq!(Chart::select_treasure_cell(&disc1, &all_reserved, &mut rng), None);

        // Every clear cell is adjacent to an island.
        let mut island_adjacent = clear_disc(1);
        island_adjacent.insert(Cell { q: 0, r: 0 }, Terrain::Island(IslandId(0)));
        assert_eq!(
            Chart::select_treasure_cell(&island_adjacent, &empty_reserved, &mut rng),
            None
        );

        // Every clear cell is adjacent to a cliff.
        let mut cliff_adjacent = clear_disc(1);
        cliff_adjacent.insert(Cell { q: 0, r: 0 }, Terrain::Cliff);
        assert_eq!(
            Chart::select_treasure_cell(&cliff_adjacent, &empty_reserved, &mut rng),
            None
        );

        // Only rock cells exist (no clear water).
        let rocks_only: BTreeMap<Cell, Terrain> = clear_disc(1).into_keys().map(|c| (c, Terrain::Rock)).collect();
        assert_eq!(
            Chart::select_treasure_cell(&rocks_only, &empty_reserved, &mut rng),
            None
        );
    }

    #[test]
    fn select_treasure_cell_is_deterministic_for_same_rng_seed() {
        let sea = clear_disc(4);
        let reserved = Chart::reserved_corners_for_radius(4);

        for seed in [0, 1, 42, 999_999, u64::MAX] {
            let mut rng_a = StdRng::seed_from_u64(seed);
            let mut rng_b = StdRng::seed_from_u64(seed);
            assert_eq!(
                Chart::select_treasure_cell(&sea, &reserved, &mut rng_a),
                Chart::select_treasure_cell(&sea, &reserved, &mut rng_b)
            );
        }
    }

    #[test]
    fn generate_places_treasure_satisfying_all_invariants() {
        let param_sets = [
            Params::default(),
            Params::default()
                .with_archipelago_radius(4)
                .with_vision_range(2)
                .with_bombard_range(1)
                .with_island_count(3)
                .with_cliff_count(0)
                .with_rock_count(2),
            Params::default()
                .with_archipelago_radius(5)
                .with_vision_range(3)
                .with_bombard_range(2)
                .with_island_count(4)
                .with_cliff_count(5)
                .with_rock_count(8),
        ];

        for params in &param_sets {
            for seed in 0..10 {
                let chart =
                    Chart::generate(seed, params).expect("expected Chart::generate to succeed for valid params");
                let treasure = chart.treasure_cell;
                let map = chart.map();

                assert_eq!(
                    map.terrain(treasure),
                    Some(Terrain::Clear),
                    "treasure {treasure:?} must be on clear water (seed {seed})"
                );

                let reserved: BTreeSet<Cell> = map
                    .corners()
                    .into_iter()
                    .flat_map(|corner| std::iter::once(corner).chain(corner.neighbours()))
                    .collect();
                assert!(
                    !reserved.contains(&treasure),
                    "treasure {treasure:?} must not be on or adjacent to a corner (seed {seed})"
                );

                for neighbour in treasure.neighbours() {
                    assert!(
                        !map.is_land(neighbour),
                        "treasure {treasure:?} must not be adjacent to land at {neighbour:?} (seed {seed})"
                    );
                }
            }
        }
    }

    #[test]
    fn generate_treasure_selection_is_deterministic() {
        let params = Params::default();
        for seed in [0, 1, 42, 123_456] {
            let first = Chart::generate(seed, &params).expect("first generation should succeed");
            let second = Chart::generate(seed, &params).expect("second generation should succeed");
            assert_eq!(first.treasure_cell, second.treasure_cell);
        }
    }

    fn is_connected_subset(cells: &BTreeSet<Cell>) -> bool {
        let Some(&start) = cells.iter().next() else {
            return false;
        };

        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        visited.insert(start);
        queue.push_back(start);

        while let Some(curr) = queue.pop_front() {
            for neighbour in curr.neighbours() {
                if cells.contains(&neighbour) && visited.insert(neighbour) {
                    queue.push_back(neighbour);
                }
            }
        }

        visited.len() == cells.len()
    }

    #[test]
    fn insert_islands_zero_count_is_noop() {
        let mut rng = StdRng::seed_from_u64(42);

        let mut empty_sea = BTreeMap::new();
        let mut empty_reserved = BTreeSet::new();
        assert!(Chart::insert_islands(&mut empty_sea, &mut empty_reserved, 0, &mut rng));
        assert!(empty_sea.is_empty());
        assert!(empty_reserved.is_empty());

        let mut sea = clear_disc(3);
        let original_sea = sea.clone();
        let mut reserved: BTreeSet<Cell> = sea.keys().copied().collect();
        let original_reserved = reserved.clone();
        assert!(Chart::insert_islands(&mut sea, &mut reserved, 0, &mut rng));
        assert_eq!(sea, original_sea);
        assert_eq!(reserved, original_reserved);
    }

    #[test]
    fn insert_islands_places_exact_connected_islands_within_size_bounds() {
        let island_count: u8 = 4;

        for seed in 0..30 {
            let mut sea = clear_disc(5);
            let mut reserved = Chart::reserved_corners_for_radius(5);
            let mut rng = StdRng::seed_from_u64(seed);

            assert!(
                Chart::insert_islands(&mut sea, &mut reserved, island_count, &mut rng),
                "expected 4 islands to fit in radius-5 disc (seed {seed})"
            );

            let mut islands: BTreeMap<IslandId, BTreeSet<Cell>> = BTreeMap::new();
            for (&cell, &terrain) in &sea {
                if let Terrain::Island(id) = terrain {
                    islands.entry(id).or_default().insert(cell);
                }
            }

            assert_eq!(islands.len(), usize::from(island_count));
            for i in 0..island_count {
                let id = IslandId(i);
                let cells = islands
                    .get(&id)
                    .unwrap_or_else(|| panic!("missing island {id:?} (seed {seed})"));
                assert!(
                    (usize::from(MIN_ISLAND_SIZE)..=usize::from(MAX_ISLAND_SIZE)).contains(&cells.len()),
                    "island {id:?} size {} out of bounds (seed {seed})",
                    cells.len()
                );
                assert!(
                    is_connected_subset(cells),
                    "island {id:?} cells {cells:?} must be connected (seed {seed})"
                );
            }
        }
    }

    #[test]
    fn insert_islands_keeps_islands_non_adjacent_and_updates_reserved() {
        let initial_reserved = Chart::reserved_corners_for_radius(5);

        for seed in 0..30 {
            let mut sea = clear_disc(5);
            let mut reserved = initial_reserved.clone();
            let mut rng = StdRng::seed_from_u64(seed);

            assert!(Chart::insert_islands(&mut sea, &mut reserved, 4, &mut rng));

            // All initial reserved entries must remain present.
            assert!(initial_reserved.is_subset(&reserved));

            for (&cell, &terrain) in &sea {
                let Terrain::Island(id) = terrain else {
                    continue;
                };
                assert!(
                    reserved.contains(&cell),
                    "island cell {cell:?} must be added to reserved (seed {seed})"
                );
                for neighbour in cell.neighbours() {
                    assert!(
                        reserved.contains(&neighbour),
                        "island neighbour {neighbour:?} must be added to reserved (seed {seed})"
                    );
                    if let Some(Terrain::Island(other_id)) = sea.get(&neighbour) {
                        assert_eq!(
                            *other_id, id,
                            "distinct islands {id:?} and {other_id:?} must not be adjacent (seed {seed})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn insert_islands_respects_reserved_and_existing_non_clear_terrain() {
        let pre_island = Cell { q: 0, r: 0 };
        let pre_cliff = Cell { q: 1, r: 0 };
        let pre_rock = Cell { q: -1, r: 0 };
        let initial_reserved = Chart::reserved_corners_for_radius(4);

        for seed in 0..30 {
            let mut sea = clear_disc(4);
            sea.insert(pre_island, Terrain::Island(IslandId(99)));
            sea.insert(pre_cliff, Terrain::Cliff);
            sea.insert(pre_rock, Terrain::Rock);

            let mut reserved = initial_reserved.clone();
            let mut rng = StdRng::seed_from_u64(seed);

            assert!(Chart::insert_islands(&mut sea, &mut reserved, 2, &mut rng));

            assert_eq!(sea.get(&pre_island), Some(&Terrain::Island(IslandId(99))));
            assert_eq!(sea.get(&pre_cliff), Some(&Terrain::Cliff));
            assert_eq!(sea.get(&pre_rock), Some(&Terrain::Rock));

            for &cell in &initial_reserved {
                if let Some(&terrain) = sea.get(&cell) {
                    assert_eq!(
                        terrain,
                        Terrain::Clear,
                        "reserved cell {cell:?} must not be overwritten (seed {seed})"
                    );
                }
            }
        }
    }

    #[test]
    fn insert_islands_truncates_growth_when_pocket_is_constrained() {
        // Single isolated clear cell surrounded by rocks.
        let origin = Cell { q: 0, r: 0 };
        for seed in 0..30 {
            let mut sea = clear_disc(1);
            for neighbour in origin.neighbours() {
                sea.insert(neighbour, Terrain::Rock);
            }
            let mut reserved = BTreeSet::new();
            let mut rng = StdRng::seed_from_u64(seed);

            assert!(Chart::insert_islands(&mut sea, &mut reserved, 1, &mut rng));
            assert_eq!(sea.get(&origin), Some(&Terrain::Island(IslandId(0))));
            for neighbour in origin.neighbours() {
                assert_eq!(sea.get(&neighbour), Some(&Terrain::Rock));
            }
        }

        // Two-cell clear pocket with every other cell reserved.
        let pocket_a = Cell { q: 0, r: 0 };
        let pocket_b = Cell { q: 1, r: 0 };
        for seed in 0..30 {
            let mut sea = clear_disc(2);
            let mut reserved: BTreeSet<Cell> = sea
                .keys()
                .copied()
                .filter(|&c| c != pocket_a && c != pocket_b)
                .collect();
            let mut rng = StdRng::seed_from_u64(seed);

            assert!(Chart::insert_islands(&mut sea, &mut reserved, 1, &mut rng));

            let island_cells: Vec<Cell> = sea
                .iter()
                .filter_map(|(&cell, &terrain)| (terrain == Terrain::Island(IslandId(0))).then_some(cell))
                .collect();
            assert!((1..=2).contains(&island_cells.len()));
            assert!(island_cells.iter().all(|&c| c == pocket_a || c == pocket_b));
        }
    }

    #[test]
    fn insert_islands_returns_false_when_no_unreserved_clear_cells_available() {
        let mut rng = StdRng::seed_from_u64(42);

        // Empty sea.
        let mut empty_sea = BTreeMap::new();
        let mut empty_reserved = BTreeSet::new();
        assert!(!Chart::insert_islands(&mut empty_sea, &mut empty_reserved, 1, &mut rng));

        // All clear cells are reserved.
        let mut reserved_sea = clear_disc(2);
        let mut all_reserved: BTreeSet<Cell> = reserved_sea.keys().copied().collect();
        assert!(!Chart::insert_islands(
            &mut reserved_sea,
            &mut all_reserved,
            1,
            &mut rng
        ));

        // No clear cells exist.
        let mut rocks_only: BTreeMap<Cell, Terrain> = clear_disc(1).into_keys().map(|c| (c, Terrain::Rock)).collect();
        let mut none_reserved = BTreeSet::new();
        assert!(!Chart::insert_islands(&mut rocks_only, &mut none_reserved, 1, &mut rng));

        // Asking for 2 islands when only 1 isolated clear cell exists.
        let mut one_cell = BTreeMap::new();
        one_cell.insert(Cell { q: 0, r: 0 }, Terrain::Clear);
        let mut one_reserved = BTreeSet::new();
        assert!(!Chart::insert_islands(&mut one_cell, &mut one_reserved, 2, &mut rng));

        // 10 non-adjacent islands cannot fit into the 13 unreserved cells of a radius-3 disc.
        let mut radius3 = clear_disc(3);
        let mut corners = Chart::reserved_corners_for_radius(3);
        assert!(!Chart::insert_islands(&mut radius3, &mut corners, 10, &mut rng));
    }

    #[test]
    fn insert_islands_is_deterministic_for_same_rng_seed() {
        for seed in [0, 1, 42, 999_999, u64::MAX] {
            let mut sea_a = clear_disc(5);
            let mut reserved_a = Chart::reserved_corners_for_radius(5);
            let mut rng_a = StdRng::seed_from_u64(seed);
            let ok_a = Chart::insert_islands(&mut sea_a, &mut reserved_a, 4, &mut rng_a);

            let mut sea_b = clear_disc(5);
            let mut reserved_b = Chart::reserved_corners_for_radius(5);
            let mut rng_b = StdRng::seed_from_u64(seed);
            let ok_b = Chart::insert_islands(&mut sea_b, &mut reserved_b, 4, &mut rng_b);

            assert_eq!(ok_a, ok_b);
            assert_eq!(sea_a, sea_b);
            assert_eq!(reserved_a, reserved_b);
        }
    }

    #[test]
    fn insert_terrain_zero_count_is_noop() {
        let mut rng = StdRng::seed_from_u64(42);

        let mut empty_sea = BTreeMap::new();
        let empty_reserved = BTreeSet::new();
        assert!(Chart::insert_terrain(
            &mut empty_sea,
            &empty_reserved,
            0,
            Terrain::Cliff,
            &mut rng
        ));
        assert!(empty_sea.is_empty());

        let mut sea = clear_disc(2);
        let original_sea = sea.clone();
        let all_reserved: BTreeSet<Cell> = sea.keys().copied().collect();
        assert!(Chart::insert_terrain(
            &mut sea,
            &all_reserved,
            0,
            Terrain::Rock,
            &mut rng
        ));
        assert_eq!(sea, original_sea);
    }

    #[test]
    fn insert_terrain_places_exact_count_of_requested_terrain() {
        for terrain in [Terrain::Cliff, Terrain::Rock] {
            let mut sea = clear_disc(3);
            let reserved = Chart::reserved_corners_for_radius(3);
            let mut rng = StdRng::seed_from_u64(42);

            // Radius-3 disc has 37 cells and 24 reserved corner cells -> 13 unreserved cells.
            assert!(Chart::insert_terrain(&mut sea, &reserved, 5, terrain, &mut rng));
            let placed = sea.values().filter(|&&t| t == terrain).count();
            let clear = sea.values().filter(|&&t| t == Terrain::Clear).count();
            assert_eq!(placed, 5);
            assert_eq!(clear, 37 - 5);

            // Filling the remaining 8 unreserved cells exactly succeeds.
            assert!(Chart::insert_terrain(&mut sea, &reserved, 8, terrain, &mut rng));
            let total_placed = sea.values().filter(|&&t| t == terrain).count();
            assert_eq!(total_placed, 13);
        }
    }

    #[test]
    fn insert_terrain_respects_reserved_and_preserves_existing_terrain() {
        let pre_island = Cell { q: 0, r: 0 };
        let pre_cliff = Cell { q: 1, r: 0 };
        let pre_rock = Cell { q: -1, r: 0 };
        let reserved = Chart::reserved_corners_for_radius(3);

        for terrain in [Terrain::Cliff, Terrain::Rock] {
            for seed in 0..20 {
                let mut sea = clear_disc(3);
                sea.insert(pre_island, Terrain::Island(IslandId(0)));
                sea.insert(pre_cliff, Terrain::Cliff);
                sea.insert(pre_rock, Terrain::Rock);

                let mut rng = StdRng::seed_from_u64(seed);
                // 13 unreserved cells minus 3 already occupied = 10 available clear cells.
                assert!(Chart::insert_terrain(&mut sea, &reserved, 10, terrain, &mut rng));

                assert_eq!(sea.get(&pre_island), Some(&Terrain::Island(IslandId(0))));
                assert_eq!(sea.get(&pre_cliff), Some(&Terrain::Cliff));
                assert_eq!(sea.get(&pre_rock), Some(&Terrain::Rock));

                for &cell in &reserved {
                    if let Some(&cell_terrain) = sea.get(&cell) {
                        assert_eq!(
                            cell_terrain,
                            Terrain::Clear,
                            "reserved cell {cell:?} must remain clear (seed {seed})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn insert_terrain_returns_false_and_leaves_sea_unchanged_when_insufficient_space() {
        let mut rng = StdRng::seed_from_u64(42);

        // Empty sea.
        let mut empty_sea = BTreeMap::new();
        let empty_reserved = BTreeSet::new();
        assert!(!Chart::insert_terrain(
            &mut empty_sea,
            &empty_reserved,
            1,
            Terrain::Cliff,
            &mut rng
        ));
        assert!(empty_sea.is_empty());

        // Off-by-one over exact unreserved capacity (13 unreserved cells in radius-3 disc).
        let mut sea = clear_disc(3);
        let original_sea = sea.clone();
        let reserved = Chart::reserved_corners_for_radius(3);
        assert!(!Chart::insert_terrain(&mut sea, &reserved, 14, Terrain::Rock, &mut rng));
        assert_eq!(sea, original_sea);

        // Existing non-clear cells reduce available capacity.
        sea.insert(Cell { q: 0, r: 0 }, Terrain::Island(IslandId(0)));
        sea.insert(Cell { q: 1, r: 0 }, Terrain::Cliff);
        let with_obstacles = sea.clone();
        assert!(!Chart::insert_terrain(&mut sea, &reserved, 12, Terrain::Rock, &mut rng));
        assert_eq!(sea, with_obstacles);
    }

    #[test]
    fn insert_terrain_is_deterministic_for_same_rng_seed() {
        let reserved = Chart::reserved_corners_for_radius(4);

        for terrain in [Terrain::Cliff, Terrain::Rock] {
            for seed in [0, 1, 42, 999_999, u64::MAX] {
                let mut sea_a = clear_disc(4);
                let mut rng_a = StdRng::seed_from_u64(seed);
                let ok_a = Chart::insert_terrain(&mut sea_a, &reserved, 10, terrain, &mut rng_a);

                let mut sea_b = clear_disc(4);
                let mut rng_b = StdRng::seed_from_u64(seed);
                let ok_b = Chart::insert_terrain(&mut sea_b, &reserved, 10, terrain, &mut rng_b);

                assert_eq!(ok_a, ok_b);
                assert_eq!(sea_a, sea_b);
            }
        }
    }

    #[test]
    fn generate_clue_within_holds_for_treasure_and_respects_slack() {
        let treasure = Cell { q: 1, r: -1 };
        let mut rng = StdRng::seed_from_u64(42);
        assert_eq!(Chart::generate_clue(ClueKind::Within, &[], treasure, 2, &mut rng), None);

        let landmarks = [Cell { q: 4, r: 0 }, Cell { q: -3, r: 2 }, Cell { q: 0, r: -4 }];
        for max_slack in 0..=2 {
            for seed in 0..20 {
                let mut rng = StdRng::seed_from_u64(seed);
                let clue = Chart::generate_clue(ClueKind::Within, &landmarks, treasure, max_slack, &mut rng)
                    .expect("Within clue should be generated when landmarks is non-empty");
                assert!(clue.holds(treasure));
                let Clue::Within { centre, radius } = clue else {
                    panic!("expected Clue::Within, got {clue:?}");
                };
                assert!(landmarks.contains(&centre));
                let dist = centre.distance(treasure);
                assert!((dist..=dist + max_slack).contains(&radius));
            }
        }
    }

    #[test]
    fn generate_clue_beyond_holds_for_treasure_and_handles_edge_cases() {
        let treasure = Cell { q: 1, r: -1 };
        let mut rng = StdRng::seed_from_u64(42);
        assert_eq!(Chart::generate_clue(ClueKind::Beyond, &[], treasure, 2, &mut rng), None);
        // Landmark at distance 0 from treasure cannot produce a valid Beyond clue.
        assert_eq!(
            Chart::generate_clue(ClueKind::Beyond, &[treasure], treasure, 2, &mut rng),
            None
        );

        let landmarks = [Cell { q: 4, r: 0 }, Cell { q: -3, r: 2 }, Cell { q: 0, r: -4 }];
        for max_slack in 0..=2 {
            for seed in 0..20 {
                let mut rng = StdRng::seed_from_u64(seed);
                let clue = Chart::generate_clue(ClueKind::Beyond, &landmarks, treasure, max_slack, &mut rng)
                    .expect("Beyond clue should be generated when landmarks are at distance >= 1");
                assert!(clue.holds(treasure));
                let Clue::Beyond { centre, radius } = clue else {
                    panic!("expected Clue::Beyond, got {clue:?}");
                };
                assert!(landmarks.contains(&centre));
                let max_radius = centre.distance(treasure) - 1;
                let min_radius = max_radius.saturating_sub(max_slack);
                assert!((min_radius..=max_radius).contains(&radius));
            }
        }
    }

    #[test]
    fn generate_clue_half_plane_holds_for_treasure_and_respects_slack() {
        let treasure = Cell { q: 2, r: -1 };
        for max_slack in 0..=2 {
            for seed in 0..20 {
                let mut rng = StdRng::seed_from_u64(seed);
                // HalfPlane does not depend on landmarks.
                let clue = Chart::generate_clue(ClueKind::HalfPlane, &[], treasure, max_slack, &mut rng)
                    .expect("HalfPlane clue should always be generated");
                assert!(clue.holds(treasure));
                let Clue::HalfPlane { axis, bound } = clue else {
                    panic!("expected Clue::HalfPlane, got {clue:?}");
                };
                let coord = match axis {
                    Axis::Q => treasure.q,
                    Axis::R => treasure.r,
                    Axis::S => treasure.s(),
                };
                let slack = max_slack.cast_signed();
                match bound {
                    Bound::AtMost(k) => assert!((coord..=coord + slack).contains(&k)),
                    Bound::AtLeast(k) => assert!((coord - slack..=coord).contains(&k)),
                }
            }
        }
    }

    #[test]
    fn generate_clue_nearer_holds_for_treasure_and_handles_edge_cases() {
        let treasure = Cell { q: 0, r: 0 };
        let mut rng = StdRng::seed_from_u64(42);
        assert_eq!(Chart::generate_clue(ClueKind::Nearer, &[], treasure, 0, &mut rng), None);
        assert_eq!(
            Chart::generate_clue(ClueKind::Nearer, &[Cell { q: 2, r: 0 }], treasure, 0, &mut rng),
            None
        );

        // Equidistant landmarks always tie and return None.
        let equidistant = [Cell { q: 2, r: 0 }, Cell { q: -2, r: 0 }, Cell { q: 0, r: 2 }];
        for seed in 0..20 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert_eq!(
                Chart::generate_clue(ClueKind::Nearer, &equidistant, treasure, 0, &mut rng),
                None
            );
        }

        // Landmarks at different distances produce valid Nearer clues.
        let landmarks = [Cell { q: 1, r: 0 }, Cell { q: 4, r: 0 }, Cell { q: -3, r: 1 }];
        let mut generated = 0;
        for seed in 0..40 {
            let mut rng = StdRng::seed_from_u64(seed);
            if let Some(clue) = Chart::generate_clue(ClueKind::Nearer, &landmarks, treasure, 0, &mut rng) {
                assert!(clue.holds(treasure));
                let Clue::Nearer { a, b } = clue else {
                    panic!("expected Clue::Nearer, got {clue:?}");
                };
                assert!(landmarks.contains(&a));
                assert!(landmarks.contains(&b));
                assert!(a.distance(treasure) < b.distance(treasure));
                generated += 1;
            }
        }
        assert!(generated > 0, "expected at least one Nearer clue to be generated");
    }

    #[test]
    fn generate_clue_is_deterministic_for_same_rng_seed() {
        let treasure = Cell { q: 1, r: -1 };
        let landmarks = [Cell { q: 4, r: 0 }, Cell { q: -2, r: 2 }, Cell { q: 0, r: -4 }];

        for seed in [0, 1, 42, 999_999, u64::MAX] {
            for kind_idx in 0..4u8 {
                let make_kind = || match kind_idx {
                    0 => ClueKind::Within,
                    1 => ClueKind::Beyond,
                    2 => ClueKind::HalfPlane,
                    _ => ClueKind::Nearer,
                };
                let mut rng_a = StdRng::seed_from_u64(seed);
                let mut rng_b = StdRng::seed_from_u64(seed);
                assert_eq!(
                    Chart::generate_clue(make_kind(), &landmarks, treasure, 2, &mut rng_a),
                    Chart::generate_clue(make_kind(), &landmarks, treasure, 2, &mut rng_b)
                );
            }
        }
    }

    #[test]
    fn collect_landmarks_includes_corners_cliffs_and_one_cell_per_island() {
        let mut sea = clear_disc(4);
        let island0_cells = [Cell { q: 0, r: 0 }, Cell { q: 1, r: 0 }];
        let island1_cells = [Cell { q: -2, r: 1 }, Cell { q: -2, r: 2 }, Cell { q: -1, r: 1 }];
        let cliff_cells = [Cell { q: 0, r: -2 }, Cell { q: 2, r: -2 }];
        let rock_cell = Cell { q: 0, r: 2 };

        for cell in island0_cells {
            sea.insert(cell, Terrain::Island(IslandId(0)));
        }
        for cell in island1_cells {
            sea.insert(cell, Terrain::Island(IslandId(1)));
        }
        for cell in cliff_cells {
            sea.insert(cell, Terrain::Cliff);
        }
        sea.insert(rock_cell, Terrain::Rock);

        let map = DefaultMap::try_new(4, sea).expect("valid map");
        let landmarks = Chart::collect_landmarks(&map);

        // 6 corners + 2 cliffs + 2 islands (one cell each) = 10 landmarks.
        assert_eq!(landmarks.len(), 10);

        for corner in map.corners() {
            assert!(landmarks.contains(&corner), "missing corner {corner:?}");
        }
        for cliff in cliff_cells {
            assert!(landmarks.contains(&cliff), "missing cliff {cliff:?}");
        }
        assert_eq!(
            island0_cells.iter().filter(|c| landmarks.contains(c)).count(),
            1,
            "expected exactly one representative cell for island 0"
        );
        assert_eq!(
            island1_cells.iter().filter(|c| landmarks.contains(c)).count(),
            1,
            "expected exactly one representative cell for island 1"
        );
        assert!(!landmarks.contains(&rock_cell), "rock must not be a landmark");
    }

    #[test]
    fn collect_landmarks_on_all_clear_map_returns_only_corners() {
        let map = DefaultMap::try_new(3, clear_disc(3)).expect("valid map");
        let landmarks = Chart::collect_landmarks(&map);
        let expected: BTreeSet<Cell> = map.corners().into_iter().collect();
        let actual: BTreeSet<Cell> = landmarks.iter().copied().collect();

        assert_eq!(landmarks.len(), 6);
        assert_eq!(actual, expected);
    }

    #[test]
    fn build_clue_pool_contains_only_sound_non_trivial_unique_clues() {
        let map = DefaultMap::try_new(4, clear_disc(4)).expect("valid map");
        let water_cells: Vec<Cell> = map.water_cells().collect();
        let landmarks = Chart::collect_landmarks(&map);
        let treasure = Cell { q: 0, r: 0 };

        for max_slack in 0..=2 {
            let mut rng = StdRng::seed_from_u64(42);
            let pool = Chart::build_clue_pool(&landmarks, &water_cells, treasure, 24, max_slack, &mut rng);

            assert!(!pool.is_empty());
            assert!(pool.len() <= 24);

            let unique: BTreeSet<Clue> = pool.iter().copied().collect();
            assert_eq!(unique.len(), pool.len(), "pool must not contain duplicate clues");

            for clue in &pool {
                assert!(clue.holds(treasure), "clue {clue:?} must hold for treasure");
                let matches = water_cells.iter().filter(|&&c| clue.holds(c)).count();
                assert!(matches > 1, "clue {clue:?} must leave more than 1 water cell");
                assert!(
                    matches < water_cells.len(),
                    "clue {clue:?} must eliminate at least 1 water cell"
                );
            }
        }
    }

    #[test]
    fn build_clue_pool_zero_target_returns_empty() {
        let map = DefaultMap::try_new(3, clear_disc(3)).expect("valid map");
        let water_cells: Vec<Cell> = map.water_cells().collect();
        let landmarks = Chart::collect_landmarks(&map);
        let mut rng = StdRng::seed_from_u64(42);

        let pool = Chart::build_clue_pool(&landmarks, &water_cells, Cell { q: 0, r: 0 }, 0, 2, &mut rng);
        assert!(pool.is_empty());
    }

    #[test]
    fn build_clue_pool_is_deterministic_for_same_rng_seed() {
        let map = DefaultMap::try_new(4, clear_disc(4)).expect("valid map");
        let water_cells: Vec<Cell> = map.water_cells().collect();
        let landmarks = Chart::collect_landmarks(&map);
        let treasure = Cell { q: 1, r: -1 };

        for seed in [0, 1, 42, 999_999, u64::MAX] {
            let mut rng_a = StdRng::seed_from_u64(seed);
            let mut rng_b = StdRng::seed_from_u64(seed);
            assert_eq!(
                Chart::build_clue_pool(&landmarks, &water_cells, treasure, 24, 2, &mut rng_a),
                Chart::build_clue_pool(&landmarks, &water_cells, treasure, 24, 2, &mut rng_b)
            );
        }
    }

    #[test]
    fn select_clues_returns_exact_island_count_pinpointing_treasure() {
        let map = DefaultMap::try_new(4, clear_disc(4)).expect("valid map");
        let water_cells: Vec<Cell> = map.water_cells().collect();
        let treasure = Cell { q: 1, r: -1 };

        // Three tight half-planes uniquely identify treasure on a hex grid (q + r + s = 0).
        let pool = vec![
            Clue::HalfPlane {
                axis: Axis::Q,
                bound: Bound::AtLeast(treasure.q),
            },
            Clue::HalfPlane {
                axis: Axis::R,
                bound: Bound::AtLeast(treasure.r),
            },
            Clue::HalfPlane {
                axis: Axis::S,
                bound: Bound::AtLeast(treasure.s()),
            },
        ];

        let mut rng = StdRng::seed_from_u64(42);
        let clues = Chart::select_clues(&pool, &water_cells, 3, &mut rng).expect("should select 3 clues");

        assert_eq!(clues.len(), 3);
        assert!((0..3).all(|i| clues.contains_key(&IslandId(i))));
        assert!(Chart::verify_solvability(&map, treasure, &clues, 3));
    }

    #[test]
    fn select_clues_handles_extra_islands_after_unique_solution() {
        let map = DefaultMap::try_new(4, clear_disc(4)).expect("valid map");
        let water_cells: Vec<Cell> = map.water_cells().collect();
        let treasure = Cell { q: 0, r: 0 };

        let pool = vec![
            Clue::HalfPlane {
                axis: Axis::Q,
                bound: Bound::AtLeast(0),
            },
            Clue::HalfPlane {
                axis: Axis::R,
                bound: Bound::AtLeast(0),
            },
            Clue::HalfPlane {
                axis: Axis::S,
                bound: Bound::AtLeast(0),
            },
            Clue::HalfPlane {
                axis: Axis::Q,
                bound: Bound::AtMost(1),
            },
            Clue::HalfPlane {
                axis: Axis::R,
                bound: Bound::AtMost(1),
            },
        ];

        let mut rng = StdRng::seed_from_u64(7);
        let clues = Chart::select_clues(&pool, &water_cells, 5, &mut rng).expect("should select 5 clues");

        assert_eq!(clues.len(), 5);
        assert!(Chart::verify_solvability(&map, treasure, &clues, 5));
    }

    #[test]
    fn select_clues_returns_none_when_pool_too_small_or_unsolvable() {
        let map = DefaultMap::try_new(4, clear_disc(4)).expect("valid map");
        let water_cells: Vec<Cell> = map.water_cells().collect();
        let mut rng = StdRng::seed_from_u64(42);

        // Pool smaller than island_count.
        let small_pool = vec![
            Clue::HalfPlane {
                axis: Axis::Q,
                bound: Bound::AtLeast(0),
            },
            Clue::HalfPlane {
                axis: Axis::R,
                bound: Bound::AtLeast(0),
            },
        ];
        assert_eq!(Chart::select_clues(&small_pool, &water_cells, 3, &mut rng), None);

        // Pool with enough clues, but their intersection still leaves multiple cells.
        let unsolvable_pool = vec![
            Clue::HalfPlane {
                axis: Axis::Q,
                bound: Bound::AtLeast(-2),
            },
            Clue::HalfPlane {
                axis: Axis::Q,
                bound: Bound::AtLeast(-1),
            },
            Clue::HalfPlane {
                axis: Axis::Q,
                bound: Bound::AtMost(2),
            },
        ];
        assert_eq!(Chart::select_clues(&unsolvable_pool, &water_cells, 3, &mut rng), None);
    }

    #[test]
    fn select_clues_is_deterministic_for_same_rng_seed() {
        let map = DefaultMap::try_new(4, clear_disc(4)).expect("valid map");
        let water_cells: Vec<Cell> = map.water_cells().collect();
        let treasure = Cell { q: 1, r: -1 };
        let pool = vec![
            Clue::HalfPlane {
                axis: Axis::Q,
                bound: Bound::AtLeast(treasure.q),
            },
            Clue::HalfPlane {
                axis: Axis::R,
                bound: Bound::AtLeast(treasure.r),
            },
            Clue::HalfPlane {
                axis: Axis::S,
                bound: Bound::AtLeast(treasure.s()),
            },
            Clue::HalfPlane {
                axis: Axis::Q,
                bound: Bound::AtMost(treasure.q),
            },
            Clue::HalfPlane {
                axis: Axis::R,
                bound: Bound::AtMost(treasure.r),
            },
        ];

        for seed in [0, 1, 42, 999_999, u64::MAX] {
            let mut rng_a = StdRng::seed_from_u64(seed);
            let mut rng_b = StdRng::seed_from_u64(seed);
            assert_eq!(
                Chart::select_clues(&pool, &water_cells, 4, &mut rng_a),
                Chart::select_clues(&pool, &water_cells, 4, &mut rng_b)
            );
        }
    }

    #[test]
    fn verify_solvability_accepts_sound_and_sufficient_clue_set() {
        let map = DefaultMap::try_new(4, clear_disc(4)).expect("valid map");
        let treasure = Cell { q: 1, r: -1 };
        let clues = BTreeMap::from([
            (
                IslandId(0),
                Clue::HalfPlane {
                    axis: Axis::Q,
                    bound: Bound::AtLeast(1),
                },
            ),
            (
                IslandId(1),
                Clue::HalfPlane {
                    axis: Axis::R,
                    bound: Bound::AtLeast(-1),
                },
            ),
            (
                IslandId(2),
                Clue::HalfPlane {
                    axis: Axis::S,
                    bound: Bound::AtLeast(0),
                },
            ),
        ]);

        assert!(Chart::verify_solvability(&map, treasure, &clues, 3));
    }

    #[test]
    fn verify_solvability_rejects_wrong_island_count_or_missing_ids() {
        let map = DefaultMap::try_new(4, clear_disc(4)).expect("valid map");
        let treasure = Cell { q: 0, r: 0 };
        let valid_clues = BTreeMap::from([
            (
                IslandId(0),
                Clue::HalfPlane {
                    axis: Axis::Q,
                    bound: Bound::AtLeast(0),
                },
            ),
            (
                IslandId(1),
                Clue::HalfPlane {
                    axis: Axis::R,
                    bound: Bound::AtLeast(0),
                },
            ),
            (
                IslandId(2),
                Clue::HalfPlane {
                    axis: Axis::S,
                    bound: Bound::AtLeast(0),
                },
            ),
        ]);

        // Mismatched island_count.
        assert!(!Chart::verify_solvability(&map, treasure, &valid_clues, 4));
        assert!(!Chart::verify_solvability(&map, treasure, &valid_clues, 2));

        // Right count, but non-contiguous IslandId keys (missing IslandId(2)).
        let gap_clues = BTreeMap::from([
            (IslandId(0), valid_clues[&IslandId(0)]),
            (IslandId(1), valid_clues[&IslandId(1)]),
            (IslandId(3), valid_clues[&IslandId(2)]),
        ]);
        assert!(!Chart::verify_solvability(&map, treasure, &gap_clues, 3));
    }

    #[test]
    fn verify_solvability_rejects_unsound_clue() {
        let map = DefaultMap::try_new(4, clear_disc(4)).expect("valid map");
        let treasure = Cell { q: 0, r: 0 };
        let unsound = BTreeMap::from([
            (
                IslandId(0),
                Clue::HalfPlane {
                    axis: Axis::Q,
                    bound: Bound::AtLeast(1), // False for treasure (0, 0)
                },
            ),
            (
                IslandId(1),
                Clue::HalfPlane {
                    axis: Axis::R,
                    bound: Bound::AtLeast(0),
                },
            ),
            (
                IslandId(2),
                Clue::HalfPlane {
                    axis: Axis::S,
                    bound: Bound::AtLeast(0),
                },
            ),
        ]);

        assert!(!Chart::verify_solvability(&map, treasure, &unsound, 3));
    }

    #[test]
    fn verify_solvability_rejects_insufficient_clues() {
        let map = DefaultMap::try_new(4, clear_disc(4)).expect("valid map");
        let treasure = Cell { q: 0, r: 0 };
        // Loose bounds leave multiple water cells surviving.
        let insufficient = BTreeMap::from([
            (
                IslandId(0),
                Clue::HalfPlane {
                    axis: Axis::Q,
                    bound: Bound::AtLeast(-1),
                },
            ),
            (
                IslandId(1),
                Clue::HalfPlane {
                    axis: Axis::R,
                    bound: Bound::AtLeast(-1),
                },
            ),
            (
                IslandId(2),
                Clue::HalfPlane {
                    axis: Axis::S,
                    bound: Bound::AtLeast(-1),
                },
            ),
        ]);

        assert!(!Chart::verify_solvability(&map, treasure, &insufficient, 3));
    }

    #[test]
    fn generate_produces_valid_map_and_solvable_clues() {
        let param_sets = [
            Params::default(),
            Params::default()
                .with_archipelago_radius(4)
                .with_vision_range(2)
                .with_bombard_range(1)
                .with_island_count(3)
                .with_cliff_count(0)
                .with_rock_count(2),
            Params::default()
                .with_archipelago_radius(5)
                .with_vision_range(3)
                .with_bombard_range(2)
                .with_island_count(4)
                .with_cliff_count(5)
                .with_rock_count(8),
        ];

        for params in &param_sets {
            let reserved_corners = Chart::reserved_corners_for_radius(params.archipelago_radius);
            for seed in 0..5 {
                let chart = Chart::generate(seed, params).expect("Chart::generate should succeed");
                let map = chart.map();
                assert_eq!(map.radius(), params.archipelago_radius);

                let mut island_ids = BTreeSet::new();
                let mut cliff_count = 0u16;
                let mut rock_count = 0u16;
                let mut sea = BTreeMap::new();

                for cell in (Cell { q: 0, r: 0 }).disc(params.archipelago_radius) {
                    let terrain = map.terrain(cell).expect("cell in disc must exist on map");
                    sea.insert(cell, terrain);
                    match terrain {
                        Terrain::Island(id) => {
                            island_ids.insert(id);
                        }
                        Terrain::Cliff => cliff_count += 1,
                        Terrain::Rock => rock_count += 1,
                        Terrain::Clear => {}
                    }
                    if reserved_corners.contains(&cell) {
                        assert_eq!(terrain, Terrain::Clear, "reserved corner cell {cell:?} must be clear");
                    }
                }

                let expected_ids: BTreeSet<IslandId> = (0..params.island_count).map(IslandId).collect();
                assert_eq!(island_ids, expected_ids);
                assert_eq!(cliff_count, params.cliff_count);
                assert_eq!(rock_count, params.rock_count);
                assert!(Chart::is_clear_water_connected(&sea));
                assert!(Chart::verify_solvability(
                    &chart.map,
                    chart.treasure_cell,
                    &chart.clues,
                    params.island_count
                ));
            }
        }
    }

    #[test]
    fn generate_is_fully_deterministic_for_same_seed_and_params() {
        let params = Params::default();
        for seed in [0, 1, 42, 123_456, u64::MAX] {
            let first = Chart::generate(seed, &params).expect("first generation should succeed");
            let second = Chart::generate(seed, &params).expect("second generation should succeed");

            assert_eq!(first.weather_seed(), second.weather_seed());
            assert_eq!(first.treasure_cell, second.treasure_cell);
            assert_eq!(first.clues, second.clues);
            for cell in (Cell { q: 0, r: 0 }).disc(params.archipelago_radius) {
                assert_eq!(first.map().terrain(cell), second.map().terrain(cell));
            }
        }
    }

    #[test]
    fn generate_distinct_seeds_produce_distinct_charts() {
        let params = Params::default();
        let seeds = [0, 1, 2, 42, 999_999];
        let mut weather_seeds = BTreeSet::new();
        let mut clue_sets = BTreeSet::new();

        for seed in seeds {
            let chart = Chart::generate(seed, &params).expect("Chart::generate should succeed");
            assert!(weather_seeds.insert(chart.weather_seed()));
            clue_sets.insert(chart.clues);
        }

        assert!(
            clue_sets.len() > 1,
            "distinct seeds should not all produce identical clues"
        );
    }

    #[test]
    fn params_returns_configured_params() {
        let param_sets = [
            Params::default(),
            Params::default()
                .with_archipelago_radius(4)
                .with_vision_range(2)
                .with_bombard_range(1)
                .with_island_count(3)
                .with_cliff_count(1)
                .with_rock_count(2)
                .with_hull_strength(5),
        ];

        for params in param_sets {
            let chart = Chart::generate(42, &params).expect("Chart::generate should succeed");
            assert_eq!(chart.params(), params);
        }
    }

    #[test]
    fn round_starts_at_one() {
        let param_sets = [
            Params::default(),
            Params::default()
                .with_archipelago_radius(4)
                .with_vision_range(2)
                .with_bombard_range(1)
                .with_island_count(3)
                .with_cliff_count(1)
                .with_rock_count(2),
        ];

        for params in &param_sets {
            for seed in [0, 1, 42] {
                let chart = Chart::generate(seed, params).expect("Chart::generate should succeed");
                assert_eq!(chart.round(), 1);
            }
        }
    }

    #[test]
    fn ships_initialized_at_corners_with_full_hull_and_no_clues() {
        let param_sets = [
            Params::default(),
            Params::default()
                .with_archipelago_radius(4)
                .with_vision_range(2)
                .with_bombard_range(1)
                .with_island_count(3)
                .with_cliff_count(1)
                .with_rock_count(2)
                .with_hull_strength(7),
        ];

        for params in &param_sets {
            let first = Chart::generate(42, params).expect("first generation should succeed");
            let second = Chart::generate(42, params).expect("second generation should succeed");

            let corners = first.map.corners();
            assert_eq!(first.ships.len(), corners.len());

            let mut positions = BTreeSet::new();
            for (idx, expected_corner) in corners.iter().copied().enumerate() {
                let ship_id = ShipId(u8::try_from(idx).expect("corner index fits in u8"));
                let ship = first
                    .ships
                    .get(&ship_id)
                    .expect("chart should contain ship for each corner index");
                let second_ship = second
                    .ships
                    .get(&ship_id)
                    .expect("second chart should contain matching ship");

                assert_eq!(ship.position, expected_corner);
                assert_eq!(first.map().terrain(ship.position), Some(Terrain::Clear));
                assert!(positions.insert(ship.position));
                assert_eq!(ship.hull, params.hull_strength);
                assert_eq!(ship.clues, BTreeSet::new());

                assert_eq!(ship.position, second_ship.position);
                assert_eq!(ship.hull, second_ship.hull);
                assert_eq!(ship.clues, second_ship.clues);
            }
        }
    }
}
