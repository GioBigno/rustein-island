# Result: Tests for `next_step`

## Changes Made
Added 11 tests and a `Corridor` test map to `mod tests` in `crates/ship/src/navigation.rs`. Non-test code unchanged.

## Validation Performed
- `cargo test -p rustein-island-ship`: 46 passed, 0 failed.
- `cargo fmt --all -- --check`: passed, after formatting one closure by hand.
- `cargo clippy -p rustein-island-ship --all-targets`: finished without errors.
- Nothing committed.

## Conversation Q&A
- **Q:** crea i test di next_step e dimmi come sostituiresti il 64 scritto a mano nei roinds
  - **A:** Added the tests. Suggested, without applying it: make `HORIZON` a documented `pub const` and write "within [`HORIZON`] rounds" in the doc of `next_step`.
