# Result: Tests for `heuristic`

## Changes Made
Added 6 tests in `mod tests` of `crates/ship/src/pathfinding.rs`.

## Validation Performed
Temporary copy with `plan` stubbed, `cargo test -p rustein-island-ship`:
```
test pathfinding::tests::heuristic_counts_the_steps_of_a_straight_line ... ok
test pathfinding::tests::heuristic_is_consistent_across_one_step ... ok
test pathfinding::tests::heuristic_is_zero_at_the_goal ... ok
test pathfinding::tests::heuristic_is_one_for_every_neighbour ... ok
test pathfinding::tests::heuristic_matches_hand_computed_off_axis_distances ... ok
test pathfinding::tests::heuristic_is_symmetric ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```
The real crate does not compile yet (E0282 in `plan`). Clippy not run. Nothing committed.

## Conversation Q&A
- **Q:** crea i test per la funzione heuristic (asked twice; the first tests and plan directory were no longer in the workspace the second time)
  - **A:** Recreated the tests.
