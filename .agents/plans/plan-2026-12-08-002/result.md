# Result: Add unit tests for `params()`, `round()`, and `ships`

## Changes Made

Added 3 unit tests in `crates/chart/src/lib.rs`:

- `params_returns_configured_params`: verifies `Chart::params()` returns the exact `Params` passed to `Chart::generate` for both default and customized parameter sets.
- `round_starts_at_one`: verifies `Chart::round()` returns `1` immediately after `Chart::generate` across multiple seeds and parameter sets.
- `ships_initialized_at_corners_with_full_hull_and_no_clues`: verifies `Chart::ships` contains `ShipId(0)..=ShipId(5)` placed at each distinct corner cell on `Terrain::Clear`, initialized with `hull == params.hull_strength` and an empty `clues` set, and deterministically identical across repeated generations with the same seed and params.

## Validation Performed

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --lib`: passed with 0 errors and 0 warnings (and 0 clippy warnings in the newly added tests).
- `cargo test`: all 73 tests in `rustein-island-chart` passed (0 failed).

## Questions and Answers

- **User**: "Add tests for params(), round() and the ships field"
- **Assistant**: Added 3 unit tests covering `Chart::params()`, `Chart::round()`, and `Chart::ships` initialization and determinism, and verified formatting, clippy, and tests.
