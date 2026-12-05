# Result: tests for `ShipState::add_clue` and `ShipState::solved_treasure`

## Changes
- `crates/ship/src/state.rs`: five unit tests and two property tests; `cargo fmt --all` applied.

## Validation
- `cargo test -p rustein-island-ship`: 21 passed.
- `cargo fmt --all -- --check`: clean.
- Clippy: still fails on the unused parameters of the methods that are `todo!()`. On a scratch
  copy with pedantic lowered to a warning, nothing is reported in the tests.

## Questions and answers
None.
