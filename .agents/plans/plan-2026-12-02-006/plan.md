# Implementation Plan: Multi-step tests for `next_step`

In `mod tests` of `crates/ship/src/navigation.rs`, add a helper that calls `next_step` round after round, then test a three-step straight route and a detour around an island and cliffs. No other code changes.

Validation: tests, `cargo fmt --all -- --check`, clippy.
