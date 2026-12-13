# Plan: tests for a sunken Ship in `runner.rs`

fd711c4 made the runner return `ShipExit::Sunk` when a `RoundResult` carries `Event::Sunk` for
our own Ship. Add tests to the `tests` module only:

- our Ship sunk by a rival or by a rock: `run_ship` returns `Sunk`, and nothing is sent for the
  `RoundOpen` that follows;
- another Ship sinking does not end the game;
- `apply_result` returns `true` only for our own `Sunk`.
