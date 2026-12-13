# Plan: regression test for `Hold` in the last branch of `decide` (#11)

The group member fixed the last branch so that it returns `Hold` when `next_step` says to wait.
Add one test of that case to the `tests` module of `crates/ship/src/brain.rs`, without changing the
logic under test, then run `cargo fmt`, `cargo clippy` (pedantic) and `cargo test`.
