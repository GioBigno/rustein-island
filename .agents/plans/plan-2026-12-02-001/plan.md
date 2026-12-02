# Implementation Plan: Tests for `heuristic`

Add a `mod tests` to `crates/ship/src/pathfinding.rs` without changing existing code: goal, neighbours, straight lines, off-axis values, symmetry, one-step consistency.

Validation: the crate does not compile (unfinished `plan`), so run the tests on a temporary copy with its body stubbed; run `cargo fmt --all -- --check`.
