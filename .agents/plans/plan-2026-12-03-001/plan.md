# Plan: Add unit tests for clue generation, solvability, and `Chart::generate` determinism

## Goal

Add thorough unit tests in `crates/chart/src/lib.rs` covering:

1. `Chart::generate_clue()` — all four `ClueKind` variants (`Within`, `Beyond`, `HalfPlane`, `Nearer`), slack bounds, empty/insufficient/equidistant landmark edge cases, and determinism.
2. `Chart::collect_landmarks()` — inclusion of all 6 corners, every cliff cell, exactly one representative cell per distinct island (including multi-cell islands), exclusion of rocks/non-corner clear water, and all-clear maps.
3. `Chart::build_clue_pool()` — soundness for treasure, non-triviality (`1 < matches < water_cells.len()`), uniqueness, `target_size` bound (including `0`), and determinism.
4. `Chart::select_clues()` — exact `IslandId(0..island_count)` assignment, unique treasure intersection, handling extra islands once 1 cell remains, failure cases (insufficient pool, unsolvable pool), and determinism.
5. `Chart::verify_solvability()` — valid solvable clue sets, wrong count or non-contiguous `IslandId`s, unsound clues, and insufficient clues (multiple surviving water cells).
6. `Chart::generate()` and determinism — full map/terrain/connectivity/treasure/clue-solvability invariants across multiple parameter sets, full determinism (map terrain, `weather_seed`, `treasure_cell`, `clues`), and distinct outputs for distinct seeds.

## Validation

- `cargo fmt --all -- --check`
- `cargo test`
- `cargo clippy --workspace --all-targets` (verifying no new warnings in added tests)
