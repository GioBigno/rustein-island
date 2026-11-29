# Result: Unit Tests for Seed Derivation and `Params` Validation

## Changes Made
- Added `#[cfg(test)] mod tests` to `crates/chart/src/lib.rs` with 18 unit tests:
  - **Seed derivation (`Chart::derive_seeds`)**:
    - `derive_seeds_is_deterministic`
    - `derive_seeds_produces_distinct_independent_seeds`
    - `derive_seeds_distinct_game_seeds_produce_distinct_outputs`
  - **`Params` validation (`Chart::validate_params` & `Chart::generate`)**:
    - `validate_params_accepts_default`
    - `validate_params_accepts_zero_cliffs_and_rocks`
    - `validate_params_accepts_minimum_valid_boundaries`
    - `validate_params_accepts_zero_vision_and_combat_values`
    - `validate_params_accepts_exact_unreserved_cell_capacity`
    - `validate_params_rejects_radius_below_minimum`
    - `validate_params_rejects_overflowing_radius`
    - `validate_params_rejects_radius_not_greater_than_vision_range`
    - `validate_params_rejects_bombard_range_exceeding_vision_range`
    - `validate_params_rejects_zero_island_count`
    - `validate_params_rejects_zero_hull_strength`
    - `validate_params_rejects_zero_round_cap`
    - `validate_params_rejects_zero_round_deadline_ms`
    - `validate_params_rejects_insufficient_unreserved_cells`
  - **Retry exhaustion**:
    - `generate_returns_exhausted_attempts_when_placement_impossible`

## Validation Performed
- `cargo fmt --all -- --check`: **Passed** (exit code 0).
- `cargo test --workspace`: **Passed** (18/18 tests in `rustein-island-chart` passed).
- `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`: Zero warnings in the new test module; 3 pre-existing warnings remain in `crates/chart/src/lib.rs` (unused imports `Round`, `ShipId`, `TurnToken` at line 5, and `clippy::redundant_field_names` at lines 197–198).

## Conversation Q&A
- **Q (initial planning)**: Asked whether to use dependency-free `StdRng` (ChaCha12) vs. a hash crate (`blake3`/`sha2`) for seed derivation, and whether `vision_range == 0` / `bombard_range == 0` / `bombard_damage == 0` should be allowed or rejected.
- **A (user implementation)**: User implemented steps 1 and 2 directly using `StdRng::seed_from_u64(game_seed)` drawing two `u64`s, enforcing `archipelago_radius >= 3`, `u32` cell-count overflow check, `archipelago_radius > vision_range`, `bombard_range <= vision_range`, `island_count >= 1`, `hull_strength >= 1`, `round_cap >= 1`, `round_deadline_ms >= 1`, and `required_cells <= unreserved_cells` (while allowing `vision_range == 0`, `bombard_range == 0`, and `bombard_damage == 0`), then requested step 3 (unit tests).
