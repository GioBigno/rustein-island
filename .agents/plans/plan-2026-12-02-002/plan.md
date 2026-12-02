# Implementation Plan: Tests for `neighbors`

Extend `mod tests` in `crates/ship/src/pathfinding.rs` without changing the function. Tests follow its comments and doc: round limit and overflow, wind, blocked cells, reservations, destination cell, rock cost, Hold, order.

Validation: the crate does not compile (unfinished `plan`), so run on a temporary copy with its body stubbed; run `cargo fmt --all -- --check`.
