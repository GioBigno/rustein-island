# Plan: Add brief documentation to `Chart::params()` and `Chart::round()`

## Goal

Add concise Rust doc comments to `Chart::params()` and `Chart::round()` in `crates/chart/src/lib.rs`, matching the existing documentation style of `Chart::weather_seed()` and `Chart::map()` and stating what each public method guarantees.

## Changes

- `crates/chart/src/lib.rs`:
  - Document `Chart::params(&self) -> Params`: returns the [`Params`] used to configure the game, which remain constant throughout the match.
  - Document `Chart::round(&self) -> Round`: returns the current [`Round`] number, starting at `1` when the chart is generated.

## Validation

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets`
- `cargo doc --no-deps --workspace`
- `cargo test`
