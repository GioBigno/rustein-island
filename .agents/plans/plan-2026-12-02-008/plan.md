# Plan: tests for `initial_candidates`

## Goal
Cover the Treasure cell rules (main.md §2.3 step 7) applied by `initial_candidates` in
`crates/ship/src/state.rs`.

## Steps
1. Add `proptest` to the `[dev-dependencies]` of `crates/ship`.
2. Unit tests on a hand-made radius-5 sea, one exclusion reason at a time: rock, Island, cliff,
   corner and corner neighbour; plus a sea with no clear water.
3. A property test on random seas: a cell is a candidate if and only if it breaks none of the rules.
