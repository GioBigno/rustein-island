# Result: adapt the tests to trusted Island ids

## Changes
- `crates/ship/src/state.rs` (tests only): removed the two unknown Island tests, rewrote the two
  tests that expected `NoClueFromIsland`, adapted the other `mark_full_strength` calls and replaced
  the two direct writes to `islands`; `cargo fmt --all` applied.

## Validation
`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`
and `cargo test --workspace` all pass (33 tests in the ship crate).

## Questions and answers
None.
