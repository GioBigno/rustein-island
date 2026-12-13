# Plan: adapt the tests to trusted Island ids

`UnknownIsland`, `NoClueFromIsland` and `island_on_map` were removed from
`crates/ship/src/state.rs`, and `mark_full_strength` no longer returns a `Result`.
Change the tests only:

- Remove the two tests about unknown Islands.
- Rewrite the `mark_full_strength` tests: it records an Island even without Clues.
- Set up `full_strength` through the public method instead of writing `islands` directly.
