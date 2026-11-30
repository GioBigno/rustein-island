#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

use ap_2026_common_code::geometry::{Cell, DefaultMap, Map, Terrain};
use ap_2026_common_code::shared::{IslandId, Params, Seed};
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
    //fn validate(&self, ship: ShipId, action: &Action) -> Result<Self::ValidatedAction, Rejection>;

    //fn apply(&mut self, action: Self::ValidatedAction) -> Vec<Report>;

    //fn advance_round(&mut self) -> Vec<Report>;

    //fn view_for(&self, ship: ShipId) -> Option<ShipView>;

    //fn spectator_view(&self) -> SpectatorView;

    //fn outcome(&self) -> Option<Outcome>;

    //fn params(&self) -> Params;
    //fn round(&self) -> Round;
}

struct GeneratedWorld {
    map: DefaultMap,
    treasure: Cell,
    // clues: BTreeMap<IslandId, Clue>,
}

impl Chart {
    fn derive_seeds(game_seed: Seed) -> (Seed, Seed) {
        let mut rng = StdRng::seed_from_u64(game_seed);

        let map_seed = rng.next_u64();
        let weather_seed = rng.next_u64();

        (map_seed, weather_seed)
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

        if params.island_count < 1 {
            return Err(InvalidParams("island_count must be at least 1"));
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
        reserved_corners: &BTreeSet<Cell>,
        rng: &mut impl RngExt,
    ) -> Option<Cell> {
        let availables: Vec<Cell> = sea
            .iter()
            .filter(|&(cell, terrain)| {
                *terrain == Terrain::Clear
                    && !reserved_corners.contains(cell)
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

    /// Generates a new [`Chart`] deterministically from a game `seed` and `params`.
    ///
    /// Given the same `seed` and `params`, this function always produces the same
    /// map and weather seed. It derives two independent
    /// seeds so that [`Chart::weather_seed`] reveals nothing about map generation.
    ///
    /// # Errors
    ///
    /// Returns:
    /// - [`GenError::InvalidParams`] if `params` violates any game or geometric invariant.
    /// - [`GenError::ExhaustedAttempts`] if a valid Archipelago cannot be constructed
    ///   within `MAX_GENERATION_ATTEMPTS` attempts.
    ///
    /// # Panics
    ///
    /// Currently panics via `todo!()` while map/treasure/clue finalization is still
    /// work in progress.
    pub fn generate(seed: Seed, params: &Params) -> Result<Self, GenError> {
        Self::validate_params(params)?;

        let (map_seed, weather_seed) = Self::derive_seeds(seed);
        let world = Self::generate_attempt(map_seed, params, MAX_GENERATION_ATTEMPTS)?;

        let chart = Chart {
            weather_seed,
            map: world.map,
            treasure_cell: world.treasure,
        };

        Ok(chart)
    }

    fn generate_attempt(seed: Seed, params: &Params, remaining_attempts: u8) -> Result<GeneratedWorld, GenError> {
        if remaining_attempts == 0 {
            return Err(GenError::ExhaustedAttempts);
        }

        let mut rng = StdRng::seed_from_u64(seed);

        let origin = Cell { q: 0, r: 0 };
        let mut sea: BTreeMap<Cell, Terrain> = origin
            .disc(params.archipelago_radius)
            .map(|cell| (cell, Terrain::Clear))
            .collect();

        //Cells that have to remain empty
        let mut reserved_corners: BTreeSet<Cell> = BTreeSet::new();

        //Insert the six vertices and their neighbours

        let r = params.archipelago_radius.cast_signed();
        let corners = [
            Cell { q: r, r: 0 },
            Cell { q: r, r: -r },
            Cell { q: 0, r: -r },
            Cell { q: -r, r: 0 },
            Cell { q: -r, r },
            Cell { q: 0, r },
        ];

        for corner in corners {
            reserved_corners.insert(corner);
            for neighbour in corner.neighbours() {
                //neighbour could be outside of the map but it is not a problem
                reserved_corners.insert(neighbour);
            }
        }

        let mut reserved = reserved_corners.clone();

        //Insert islands
        for i in 0..params.island_count {
            let availables: Vec<Cell> = sea.keys().copied().filter(|c| !reserved.contains(c)).collect();

            if availables.is_empty() {
                return Chart::generate_attempt(seed.wrapping_add(1), params, remaining_attempts - 1);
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

            for c in footprint {
                reserved.insert(c);
                for neighbour in c.neighbours() {
                    //neighbour could be outside of the map but it is not a problem
                    reserved.insert(neighbour);
                }
            }
        }

        //Insert cliffs
        let mut availables: Vec<Cell> = sea.keys().copied().filter(|c| !reserved.contains(c)).collect();
        if availables.len() < usize::from(params.cliff_count) {
            return Chart::generate_attempt(seed.wrapping_add(1), params, remaining_attempts - 1);
        }

        availables.shuffle(&mut rng);
        for cell in availables.into_iter().take(usize::from(params.cliff_count)) {
            sea.insert(cell, Terrain::Cliff);
        }

        //Insert rocks
        let mut availables: Vec<Cell> = sea
            .iter()
            .filter(|&(cell, terrain)| *terrain == Terrain::Clear && !reserved_corners.contains(cell))
            .map(|(&cell, _)| cell)
            .collect();

        if availables.len() < usize::from(params.rock_count) {
            return Chart::generate_attempt(seed.wrapping_add(1), params, remaining_attempts - 1);
        }

        availables.shuffle(&mut rng);
        for cell in availables.into_iter().take(usize::from(params.rock_count)) {
            sea.insert(cell, Terrain::Rock);
        }

        //Check water connectivity
        if !Self::is_clear_water_connected(&sea) {
            return Chart::generate_attempt(seed.wrapping_add(1), params, remaining_attempts - 1);
        }

        //Pick a clear water cell for treasure
        let Some(treasure) = Self::select_treasure_cell(&sea, &reserved_corners, &mut rng) else {
            return Chart::generate_attempt(seed.wrapping_add(1), params, remaining_attempts - 1);
        };

        let Ok(map) = DefaultMap::try_new(params.archipelago_radius, sea.clone()) else {
            return Chart::generate_attempt(seed.wrapping_add(1), params, remaining_attempts - 1);
        };

        Ok(GeneratedWorld { map, treasure })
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
            .with_island_count(1)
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
            .with_island_count(1)
            .with_cliff_count(0)
            .with_rock_count(0);
        assert_eq!(Chart::validate_params(&params), Ok(()));
    }

    #[test]
    fn validate_params_accepts_exact_unreserved_cell_capacity() {
        // Radius 3 has 3 * 3 * 4 + 1 = 37 total cells and 24 reserved corner cells -> 13 unreserved cells.
        // 1 island + 6 cliffs + 5 rocks + 1 treasure = 13 required cells.
        let params = Params::default()
            .with_archipelago_radius(3)
            .with_vision_range(2)
            .with_bombard_range(1)
            .with_island_count(1)
            .with_cliff_count(6)
            .with_rock_count(5);
        assert_eq!(Chart::validate_params(&params), Ok(()));
    }

    #[test]
    fn validate_params_rejects_radius_below_minimum() {
        for radius in 0..3 {
            let params = Params::default()
                .with_archipelago_radius(radius)
                .with_vision_range(0)
                .with_bombard_range(0)
                .with_island_count(1)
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
    fn validate_params_rejects_zero_island_count() {
        let params = Params::default().with_island_count(0);
        assert_invalid_params(&params);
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
        // Radius 3 has 13 unreserved cells; 1 + 6 + 6 + 1 = 14 required cells.
        let params = Params::default()
            .with_archipelago_radius(3)
            .with_vision_range(2)
            .with_bombard_range(1)
            .with_island_count(1)
            .with_cliff_count(6)
            .with_rock_count(6);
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
        let reserved = reserved_corners_for_radius(3);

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
        let reserved = reserved_corners_for_radius(4);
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
        let reserved = reserved_corners_for_radius(4);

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
                .with_archipelago_radius(3)
                .with_vision_range(2)
                .with_bombard_range(1)
                .with_island_count(1)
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
}
