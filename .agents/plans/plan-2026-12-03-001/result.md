# Result: Add unit tests for clue generation, solvability, and `Chart::generate` determinism

## Changes Made

Added 21 unit tests in `crates/chart/src/lib.rs`:

- **`generate_clue()`**:
  - `generate_clue_within_holds_for_treasure_and_respects_slack`
  - `generate_clue_beyond_holds_for_treasure_and_handles_edge_cases`
  - `generate_clue_half_plane_holds_for_treasure_and_respects_slack`
  - `generate_clue_nearer_holds_for_treasure_and_handles_edge_cases`
  - `generate_clue_is_deterministic_for_same_rng_seed`
- **`collect_landmarks()`**:
  - `collect_landmarks_includes_corners_cliffs_and_one_cell_per_island`
  - `collect_landmarks_on_all_clear_map_returns_only_corners`
- **`build_clue_pool()`**:
  - `build_clue_pool_contains_only_sound_non_trivial_unique_clues`
  - `build_clue_pool_zero_target_returns_empty`
  - `build_clue_pool_is_deterministic_for_same_rng_seed`
- **`select_clues()`**:
  - `select_clues_returns_exact_island_count_pinpointing_treasure`
  - `select_clues_handles_extra_islands_after_unique_solution`
  - `select_clues_returns_none_when_pool_too_small_or_unsolvable`
  - `select_clues_is_deterministic_for_same_rng_seed`
- **`verify_solvability()`**:
  - `verify_solvability_accepts_sound_and_sufficient_clue_set`
  - `verify_solvability_rejects_wrong_island_count_or_missing_ids`
  - `verify_solvability_rejects_unsound_clue`
  - `verify_solvability_rejects_insufficient_clues`
- **`Chart::generate()` and determinism**:
  - `generate_produces_valid_map_and_solvable_clues`
  - `generate_is_fully_deterministic_for_same_seed_and_params`
  - `generate_distinct_seeds_produce_distinct_charts`

## Validation Performed

- `cargo fmt --all -- --check`: passed.
- `cargo test`: all 70 tests in `rustein-island-chart` passed (0 failed).
- `cargo clippy --workspace --all-targets`: passed with 0 errors and 0 warnings.

## Questions and Answers

- **User**: "Add tests for generate_clue(), collect_landmarks(), build_clue_pool(), select_clues(), verify_solvability(). Also test Chart::generate and determinism"
- **Assistant**: Implemented 21 unit tests covering all requested functions, edge cases, invariants, and determinism.
