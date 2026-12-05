# Result: tests for `initial_candidates`

## Changes
- `crates/ship/src/state.rs`: four unit tests and one property test for `initial_candidates`.
- `crates/ship/Cargo.toml`, `Cargo.lock`: `proptest` added as a dev-dependency.

## Validation
- `cargo test -p rustein-island-ship`: 5 passed.
- `cargo fmt --all -- --check`: clean.
- `cargo clippy -p rustein-island-ship --all-targets -- -W clippy::pedantic`: still reports
  unused-code warnings and errors coming from the unfinished skeleton, none in the tests.

## Questions and answers
None.
