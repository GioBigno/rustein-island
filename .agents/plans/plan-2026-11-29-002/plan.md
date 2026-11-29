# Plan: Add Unit Tests for Seed Derivation and `Params` Validation

## Goal
Implement step 3 (testing plan) for `crates/chart/src/lib.rs` to thoroughly test:
1. Deterministic, independent seed derivation (`Chart::derive_seeds`).
2. Complete `Params` validation (`Chart::validate_params`) and fast-fail behavior in `Chart::generate`.
3. Retry exhaustion (`GenError::ExhaustedAttempts`) in `Chart::generate` when parameters pass validation but placement cannot succeed.

## Planned Changes
Add a `#[cfg(test)] mod tests` block to `crates/chart/src/lib.rs` covering:

### Seed Derivation Tests
- `derive_seeds_is_deterministic`: same game seed always yields identical `(map_seed, weather_seed)`.
- `derive_seeds_produces_distinct_independent_seeds`: for multiple seeds (including `0`, `1`, `42`, `u64::MAX`), `map_seed != weather_seed`, `map_seed != game_seed`, and `weather_seed != game_seed`.
- `derive_seeds_distinct_game_seeds_produce_distinct_outputs`: distinct game seeds produce distinct map and weather seeds.

### `Params` Validation Tests
- Valid configurations:
  - `Params::default()`
  - Zero `cliff_count` and `rock_count`
  - Minimum valid boundary (`archipelago_radius = 3`, `vision_range = 2`, `bombard_range = 2`, `island_count = 1`, `hull_strength = 1`, `round_cap = 1`, `round_deadline_ms = 1`)
  - Exact unreserved-cell capacity boundary on radius 3 (`13` unreserved cells)
- Invalid configurations (asserting `Err(GenError::InvalidParams(msg))` with non-empty descriptive messages, tested via both `Chart::validate_params` and `Chart::generate`):
  - `archipelago_radius < 3` (`0`, `1`, `2`)
  - `archipelago_radius` overflowing `u32` cell count (`37_837`, `u32::MAX`)
  - `archipelago_radius <= vision_range` (equal and less-than)
  - `bombard_range > vision_range`
  - `island_count == 0`
  - `hull_strength == 0`
  - `round_cap == 0`
  - `round_deadline_ms == 0`
  - `required_cells > unreserved_cells`

### Generation Retry Exhaustion Test
- `generate_returns_exhausted_attempts_when_placement_impossible`: valid params on radius 3 with too many islands to place non-adjacently (`island_count = 10`) return `Err(GenError::ExhaustedAttempts)`.

## Validation
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`
- `cargo test --workspace`
