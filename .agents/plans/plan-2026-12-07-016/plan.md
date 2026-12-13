# Plan: unit tests for the decision logic (#11)

Replace the commented-out `tests` module at the end of `crates/ship/src/brain.rs` with tests of
`decide`, without changing the code under test:

- each of the five priority branches, and the order between them;
- the `Hold` fallback;
- the nearest and reachable Island choice of the last branch;
- one property test: no panic on random seas, and every `Move` goes to a neighbouring water cell.

Validate with `cargo fmt`, `cargo clippy` (pedantic) and `cargo test`. No git commands that write.
