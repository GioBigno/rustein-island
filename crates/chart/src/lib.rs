#![deny(unsafe_code)]
#![deny(clippy::pedantic)]

use ap_2026_common_code::geometry::{Cell, DefaultMap, Map, Terrain};
use ap_2026_common_code::shared::{IslandId, Params, Round, Seed, ShipId, TurnToken};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, RngExt, SeedableRng};
use std::collections::BTreeMap;
use std::collections::BTreeSet;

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
    // treasure: Cell,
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
    ///  and never changes over the course of the game.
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
                "bombard_range must be less than or equals to vision_range",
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

        //Insert the six vertecies and their neighbours

        let r = params.archipelago_radius.cast_signed();
        let corners = [
            Cell { q: r, r: 0 },
            Cell { q: r, r: -r },
            Cell { q: 0, r: -r },
            Cell { q: -r, r: 0 },
            Cell { q: -r, r: r },
            Cell { q: 0, r: r },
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

        todo!()
    }
}
