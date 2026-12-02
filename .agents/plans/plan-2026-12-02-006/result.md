# Result: Multi-step tests for `next_step`

## Changes Made
In `mod tests` of `crates/ship/src/navigation.rs`: helper `sail`, `next_step_sails_a_straight_route_of_several_steps` and `next_step_goes_around_islands_and_cliffs`. Non-test code unchanged.

## Validation Performed
- `cargo test -p rustein-island-ship`: 48 passed, 0 failed.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy -p rustein-island-ship --all-targets`: finished without errors.
- Nothing committed.

## Conversation Q&A
- **Q:** aggiungere un test per aggirare un isola, o una scogliera con next_step, e un percorso dritto di più passi
  - **A:** Added both tests.
