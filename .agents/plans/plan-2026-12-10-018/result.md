# Result: test suggestions from the review of PR #24 (#11)

## Changes
- `crates/ship/src/brain.rs`, tests only (written by Claude):
  - `never_panics_and_only_moves_to_neighbouring_water` now also checks that a `Move` never sails
    into the wind and that a `Moor` names an adjacent Island;
  - `skips_an_island_that_cannot_be_reached` now checks that the move gets closer to the reachable
    Island.

## Validation
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`
  and `cargo test --workspace` pass (102 tests in the ship crate).

## Earlier work by Claude not recorded until now
- Commit `60d30be` includes changes by Claude to `crates/ship/src/brain.rs`: rewritten comments and
  the tests `never_enters_a_rock_that_would_sink_the_ship` and `does_not_choose_a_rock_as_an_anchorage`.
- Claude ran `git push` of `feat/ship-decision-logic` when the group member typed `git push` in the chat.

## Still open
The review point "Visited vs. full_strength" is only partly applied: the moored branch was changed by
the group member, but the `Moor` branch and `unvisited_island_nearest` still use `contains_key`.

## Questions and answers
Asked in Italian since `plan-2026-12-07-017`; answers in short. The application code was written by
the group member, with explanations and snippets from Claude.

- Is my function that picks the shortest route right? `best_path` started at 0, so nothing was chosen.
- Are the changes good? The sort of the anchorages was missing.
- Why sort if the loop visits every cell? To break ties, and to stop the loop early.
- Check the code again (several times). Unused parentheses, then two inverted comparisons.
- Does `u32::try_from` force handling `Ok` and `Err`? No, `if let Ok` is enough.
- Adapt the tests and fix the comments. Done (commit `60d30be`).
- `git push`; did Claude run it? Yes.
- What is left for the PR? "Visited vs. full_strength" and the two test suggestions.
- Feedback on my change for that point? It did not change the behaviour; `contains_key` is still used.
- Should `None` not give false? No: an Island never visited still owes its Clue.
- Fix the two missing tests and record it in `.agents`. This task.
