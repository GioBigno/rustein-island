# Result: tests for a sunken Ship in `runner.rs`

## Changes
- `crates/ship/src/runner.rs`, `tests` module only, three new tests:
  - `own_sinking_ends_the_game_and_nothing_is_sent_after_it`: `Event::Sunk` for our Ship (by a
    rival and by a rock) makes `run_ship` return `ShipExit::Sunk`; no `Submit` for the next round.
  - `another_ship_sinking_does_not_end_the_game`: a rival's `Sunk` changes nothing.
  - `apply_result_reports_only_our_own_sinking`.

## Validation
- `cargo fmt --all -- --check`: passes.
- `cargo test -p rustein-island-ship runner`: 25 passed.
- `cargo clippy -p rustein-island-ship --all-targets -- -W clippy::pedantic -D warnings`: no
  findings in `runner.rs` (the pre-existing `pathfinding.rs` findings remain).

## Questions and answers
None.
