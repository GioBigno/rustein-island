# Implementation Plan: Tests for `next_step`

Add tests to `mod tests` in `crates/ship/src/navigation.rs`, leaving other code unchanged: all four variants, wind, occupied cells, rocks, horizon, last round.
Only describe how to replace the hand-written "64" in the documentation.
Validation: tests, `cargo fmt --all -- --check`, clippy.
