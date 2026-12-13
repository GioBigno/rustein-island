# Plan: tests for `ShipState::add_clue` and `ShipState::solved_treasure`

Add tests to the `tests` module of `crates/ship/src/state.rs`, without changing the code under test:

- `add_clue`: filtering, recording the Clue, repeating it, contradiction leaving the state unchanged.
- `solved_treasure`: `None` with several candidates, `Some` with exactly one.
- Property tests: true Clues never rule out the Treasure; their order does not matter.
