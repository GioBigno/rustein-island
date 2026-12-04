# Result: tests for `ShipState::mark_full_strength`

## Changes
- `crates/ship/src/state.rs`: five unit tests; `cargo fmt --all` applied.

## Validation
`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`
and `cargo test --workspace` all pass (35 tests in the ship crate).

## Questions and answers
None.
