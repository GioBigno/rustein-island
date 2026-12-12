# Plan: Add unit tests for `params()`, `round()`, and `ships`

## Goal

Add unit tests in `crates/chart/src/lib.rs` verifying `Chart::params()`, `Chart::round()`, and the initial state of `Chart::ships` produced by `Chart::generate()`.

## Changes

- `crates/chart/src/lib.rs` (`mod tests`):
  1. `params_returns_configured_params`: verify `chart.params()` equals the `Params` passed to `Chart::generate` for both default and customized parameter sets.
  2. `round_starts_at_one`: verify `chart.round()` returns `1` immediately after `Chart::generate` across multiple seeds and parameter sets.
  3. `ships_initialized_at_corners_with_full_hull_and_no_clues`: verify `chart.ships` has exactly `ShipId(0)..=ShipId(5)`, each ship is positioned at the corresponding corner cell from `chart.map.corners()` on `Terrain::Clear`, all positions are distinct, each ship has `hull == params.hull_strength` (tested with default and custom `hull_strength`), each ship has an empty `clues` set, and initialization is deterministic for the same seed and params.

## Validation

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --lib`
- `cargo test`
