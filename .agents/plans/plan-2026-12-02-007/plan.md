# Plan: cache the wind in the planner

1. `neighbors` takes the wind of `s.round` as a parameter.
2. `plan` computes each round's wind once, in a lazily filled map.
3. Tests call `neighbors` through a `successors` helper.
4. Add a test for a `u32::MAX` rock penalty.
5. Run `cargo fmt --all`, clippy (pedantic) and the workspace tests.

`wind_at(seed, Round::MAX)` is safe: it only generates block `round / 30`.
