# Plan: test suggestions from the review of PR #24 (#11)

Change only the `tests` module of `crates/ship/src/brain.rs`:

- `never_panics_and_only_moves_to_neighbouring_water`: also assert that a `Move` never sails into
  the wind and that a `Moor` names an Island next to the Ship;
- `skips_an_island_that_cannot_be_reached`: assert that the Ship sails towards the reachable Island,
  not just that it moves.

The logic under test is not changed. Validate with `cargo fmt`, `cargo clippy` (pedantic) and
`cargo test`. No git commands that write.
