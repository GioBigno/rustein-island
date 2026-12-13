# Result: readapt the `runner.rs` tests to `ShipChannelManager` and `RusteinShip`

## Changes
- `crates/ship/src/runner.rs`, `tests` module only:
  - `channels(capacity)` builds one Ship's channels with Common_Code's `ChannelGenerator`: the
    Ship gets a `ShipChannelManager`, the test keeps the raw Admiralty-side `tx`/`rx`.
  - `run`, `closed_channel_to_the_admiralty_ends_the_game`, `endpoints_are_dropped_on_return` and
    `round_open_view_is_applied_before_deciding` use it; `drain` was removed.
  - New `rustein_ship_plays_once`: `RusteinShip::run` plays, drops its endpoints, and a second
    call does nothing.
  - New `submit_to_a_full_channel_is_dropped_and_the_game_goes_on`: with a capacity-1 channel the
    second `Submit` is dropped and `play_round` still returns `Ok`.

## Validation
- `cargo fmt --all -- --check`: passes.
- `cargo test --workspace`: passes (124 tests in the ship crate, 22 in `runner`).
- `cargo clippy -p rustein-island-ship --all-targets -- -W clippy::pedantic -D warnings`: no
  findings in `runner.rs`; the four pre-existing `assert_is_empty` findings in `pathfinding.rs`
  (another author) remain.

## Questions and answers
None.
