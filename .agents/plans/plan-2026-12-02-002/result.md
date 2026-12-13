# Result: Tests for `neighbors`

## Changes Made
Added 8 tests and helpers to `mod tests` in `crates/ship/src/pathfinding.rs`. `neighbors` is unchanged.

## Validation Performed
- Temporary copy with `plan` stubbed: 12 passed, 2 failed (`neighbors_adds_the_rock_penalty_to_moves_only`, `neighbors_moves_to_the_adjacent_cell_in_the_next_round`).
- Same copy with the Move line using `cell` and `cost`: 14 passed.
- The real crate does not compile (E0282 in `plan`).
- `cargo fmt --all -- --check` fails on formatting inside `neighbors`, left as is.
- Clippy not run. Nothing committed.

## Conversation Q&A
- **Q:** Test per la funzione neighbors
  - **A:** Added the tests; they expose two bugs in the Move successor.
