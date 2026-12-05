# Result: tests for `ShipState::eliminate_declared`

## Changes
- `crates/ship/src/state.rs`: four unit tests; `cargo fmt --all` applied.

## Validation
`cargo test -p rustein-island-ship`: 30 passing. `cargo fmt --all -- --check`: clean.
Clippy still fails because `mark_full_strength` is `todo!()`.

## Questions and answers
None.
