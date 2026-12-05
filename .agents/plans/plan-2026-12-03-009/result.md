# Result: tests for `ShipState::new` and `ShipState::update`

## Changes
- `crates/ship/src/state.rs`: nine unit tests for `new` and `update`; `cargo fmt --all` applied.

## Validation
- `cargo test -p rustein-island-ship`: 14 passed.
- `cargo fmt --all -- --check`: clean.
- Clippy: still fails on the unused parameters of the methods that are `todo!()`. On a scratch
  copy with pedantic lowered to a warning, those are the only reports.

## Questions and answers
None.
