# Result: tests for `crates/ship/src/runner.rs`

## Changes
- `crates/ship/src/runner.rs`: new `#[cfg(test)] mod tests` with 19 unit tests; the code under
  test is unchanged. `run_ship` is driven through preloaded unbounded channels on the test
  thread (no threads or timeouts). Covered: closed channel before `Welcome`, messages ignored
  before `Welcome`, `InvalidWelcome`, one `Submit` per `RoundOpen` with its round and token,
  `GameOver` for every `EndReason` and nothing sent after it, a second `Welcome` / `Rejected` /
  inbox letters not stopping the game, a closed channel to the Admiralty, endpoints dropped on
  return; `Ship` view/event handling (position, hull, round, mooring, Island Clues, contradictory
  Clue, `NothingMore`, ignored answers and events, `Declared`, sunk and stale views);
  `time_budget` and `summary`.

## Validation
- `cargo fmt --all -- --check`: passes.
- `cargo test --workspace`: passes (103 tests in the ship crate).
- `cargo clippy -p rustein-island-ship --all-targets -- -W clippy::pedantic -D warnings`: no
  findings in `runner.rs`. It still fails on four `clippy::assert_is_empty` findings in
  `pathfinding.rs` tests, which predate this task and belong to another author, so they were
  left alone.

## Questions and answers
None.
