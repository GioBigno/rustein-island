# Implementation Plan: Tests for Treasure Cell Selection

## Goal
Add comprehensive unit and integration tests for treasure cell selection in `crates/chart/src/lib.rs`, verifying all placement invariants (clear water only, not a corner or corner neighbour, not adjacent to land, rocks and map edges allowed, empty-candidate retry handling, and determinism).

## Refactoring for Testability & Clippy Compliance
1. Extract the inline treasure selection block in `Chart::generate_attempt` into a private helper method:
   ```rust
   fn select_treasure_cell(
       sea: &BTreeMap<Cell, Terrain>,
       reserved_corners: &BTreeSet<Cell>,
       rng: &mut impl RngExt,
   ) -> Option<Cell>
   ```
   - Preserves the exact selection logic and RNG consumption order.
   - Replaces `is_none_or(|t| t.is_water())` with `is_none_or(Terrain::is_water)` to satisfy `clippy::redundant_closure_for_method_calls`.
   - Reduces `Chart::generate_attempt` below 100 lines to satisfy `clippy::too_many_lines`.
2. Annotate `Chart::treasure_cell` with `#[allow(dead_code)]` (temporary until clue generation and `Declare` action read it in non-test builds) so `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings` passes cleanly.

## Planned Test Cases
Add a test helper `reserved_corners_for_radius(radius: u32) -> BTreeSet<Cell>` in `mod tests` and the following tests:

### Direct unit tests for `Chart::select_treasure_cell`
1. `select_treasure_cell_picks_only_clear_water`
   - A map containing `Terrain::Rock`, `Terrain::Cliff`, `Terrain::Island`, and a single non-land-adjacent `Terrain::Clear` cell always returns that clear cell.
2. `select_treasure_cell_excludes_reserved_corners_and_their_neighbours`
   - On a radius-3 all-clear disc with reserved corners, repeated draws across many RNG seeds never return any cell in `reserved_corners`.
3. `select_treasure_cell_excludes_cells_adjacent_to_island`
   - Clear cells neighbouring a `Terrain::Island` cell are never selected; only clear cells with no land neighbours are eligible.
4. `select_treasure_cell_excludes_cells_adjacent_to_cliff`
   - Clear cells neighbouring a `Terrain::Cliff` cell are never selected; only clear cells with no land neighbours are eligible.
5. `select_treasure_cell_allows_cells_adjacent_to_rock`
   - A `Terrain::Clear` cell surrounded by `Terrain::Rock` cells (water, not land) is eligible and returned.
6. `select_treasure_cell_allows_non_corner_boundary_cells`
   - A `Terrain::Clear` cell on the outer boundary of the disc (whose out-of-bounds neighbours are absent from `sea`) is eligible when not reserved and not adjacent to land.
7. `select_treasure_cell_returns_none_when_no_candidates_exist`
   - Returns `None` for:
     - an empty `sea` map,
     - a map where all clear cells are in `reserved_corners`,
     - a map where every unreserved clear cell is adjacent to `Terrain::Island` or `Terrain::Cliff`,
     - a map where every unreserved water cell is `Terrain::Rock`.
8. `select_treasure_cell_is_deterministic_for_same_rng_seed`
   - Two `StdRng` instances initialized with the same seed select the exact same cell.

### End-to-end tests through `Chart::generate`
9. `generate_places_treasure_satisfying_all_invariants`
   - Across multiple seeds and parameter sets (default params, minimum radius 3, and dense obstacle layouts), `Chart::generate` places `treasure_cell` on `Terrain::Clear`, outside all corners and their neighbours, and with no land (`Island` or `Cliff`) neighbours.
10. `generate_treasure_selection_is_deterministic`
    - Calling `Chart::generate` twice with the same seed and params produces identical `treasure_cell` coordinates.

## Validation
- `cargo test -p rustein-island-chart`
- `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`
- `cargo fmt --all -- --check`
