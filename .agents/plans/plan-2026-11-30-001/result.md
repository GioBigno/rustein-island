# Result: Tests for Treasure Cell Selection

## Changes Made
- Extracted `Chart::select_treasure_cell(sea, reserved_corners, rng) -> Option<Cell>` from `Chart::generate_attempt` in `crates/chart/src/lib.rs` (preserving identical selection logic and RNG consumption, replacing `|t| t.is_water()` with `Terrain::is_water`, and keeping `generate_attempt` within `clippy::too_many_lines`).
- Annotated `Chart::treasure_cell` with `#[allow(dead_code)]` temporarily so non-test builds pass `-D warnings` until clue generation and `Declare` validation read it.
- Added helper `reserved_corners_for_radius(radius: u32) -> BTreeSet<Cell>` and 10 tests in `crates/chart/src/lib.rs` (`mod tests`):
  - `select_treasure_cell_picks_only_clear_water`
  - `select_treasure_cell_excludes_reserved_corners_and_their_neighbours`
  - `select_treasure_cell_excludes_cells_adjacent_to_island`
  - `select_treasure_cell_excludes_cells_adjacent_to_cliff`
  - `select_treasure_cell_allows_cells_adjacent_to_rock`
  - `select_treasure_cell_allows_non_corner_boundary_cells`
  - `select_treasure_cell_returns_none_when_no_candidates_exist`
  - `select_treasure_cell_is_deterministic_for_same_rng_seed`
  - `generate_places_treasure_satisfying_all_invariants`
  - `generate_treasure_selection_is_deterministic`

## Validation Performed
- `cargo test -p rustein-island-chart` — passed (37 passed, 0 failed).
- `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings` — passed with no warnings.
- `cargo fmt --all -- --check` — passed with no formatting differences.

## Conversation Q&A
- **Q:** Write tests for the treasure cell selection
  - **A:** Extracted `Chart::select_treasure_cell` for direct unit testing and clippy compliance, added 8 unit tests for `select_treasure_cell` and 2 end-to-end tests through `Chart::generate` in `crates/chart/src/lib.rs`, and verified with `cargo test`, `cargo clippy`, and `cargo fmt`.
