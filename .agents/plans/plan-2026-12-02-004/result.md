# Result: `NextStep` and anchorage tests

## Changes Made
In `crates/ship/src/navigation.rs`:
- Added `pub enum NextStep`; `next_step` now returns it. Docs updated, including that it currently panics (`todo!()`).
- Added 8 tests for `anchorage_cells` and `anchorage_distance`, with a `TestMap`.

## Validation Performed
- `cargo test -p rustein-island-ship`: 35 passed, 0 failed.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy -p rustein-island-ship --all-targets`: no warnings or errors.
- Nothing committed.

## Conversation Q&A
- **Q:** Create tests for the two functions and replace `Option<Cell>` with an enum (verbatim in `initial-prompt.md`).
  - **A:** Done as above. "The two functions" was read as `anchorage_cells` and `anchorage_distance`; `next_step` was not implemented.
