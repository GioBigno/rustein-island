# Implementation Plan: Tests for `plan` and `reconstruct`

Extend `mod tests` in `crates/ship/src/pathfinding.rs` without changing other code.

- `reconstruct`: empty map, chronological order, unrelated branches.
- `plan`: start on goal, blocked and enclosed goals, wind, obstacles, reservations, rocks, `max_round`, determinism.
- A replay helper checks every returned plan against the movement rules; costs are compared with an independent round-by-round search.

Validation: `cargo test -p rustein-island-ship`, `cargo fmt --all -- --check`, clippy.
