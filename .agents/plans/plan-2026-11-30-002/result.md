# Result: Tests for `insert_islands()` and `insert_terrain()`

## Changes Made
- Added helper `is_connected_subset` and 12 unit tests in `crates/chart/src/lib.rs` (`mod tests`):
  - `insert_islands_zero_count_is_noop`
  - `insert_islands_places_exact_connected_islands_within_size_bounds`
  - `insert_islands_keeps_islands_non_adjacent_and_updates_reserved`
  - `insert_islands_respects_reserved_and_existing_non_clear_terrain`
  - `insert_islands_truncates_growth_when_pocket_is_constrained`
  - `insert_islands_returns_false_when_no_unreserved_clear_cells_available`
  - `insert_islands_is_deterministic_for_same_rng_seed`
  - `insert_terrain_zero_count_is_noop`
  - `insert_terrain_places_exact_count_of_requested_terrain`
  - `insert_terrain_respects_reserved_and_preserves_existing_terrain`
  - `insert_terrain_returns_false_and_leaves_sea_unchanged_when_insufficient_space`
  - `insert_terrain_is_deterministic_for_same_rng_seed`

## Validation Performed
- `cargo test -p rustein-island-chart` — passed (49 passed, 0 failed).
- `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings` — passed with no warnings.
- `cargo fmt --all -- --check` — passed with no formatting differences.

## Conversation Q&A
- **Q:** Add tests for insert_islands() and insert_terrain()
  - **A:** Added 7 unit tests for `Chart::insert_islands` and 5 unit tests for `Chart::insert_terrain` in `crates/chart/src/lib.rs`, covering normal placement, invariants, constrained growth, failure paths, non-mutation on failure, and RNG determinism; verified with `cargo test`, `cargo clippy`, and `cargo fmt`.
