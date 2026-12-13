# Plan: integration tests for `RusteinShip` (issue #13)

## Where
- `crates/ship/tests/common/mod.rs`: the helpers (a stub Admiralty and scenario builders).
  Cargo does not compile `tests/common/mod.rs` as a test target, so the tests themselves go in
  `crates/ship/tests/rustein_ship.rs`, which does `mod common;`.

## Stub Admiralty (`common::play`)
- Real WG channels from `generate_all_channel_managers`; `RusteinShip::run` on its own thread.
- Sends `Welcome`, then for each round up to `Params::round_cap`: `RoundOpen` (deadline
  `Params::round_deadline_ms`), waits with `receive_from_ship`, resolves the action, sends
  `RoundResult` with a configurable inbox; ends with `GameOver`.
- Rules, only those the brain uses: `Move` to a neighbouring clear, unoccupied cell; `Moor` next
  to the named Island; `AskClue` gives the Island's Clue the first time, `NothingMore` after;
  `Declare` on the Treasure wins, elsewhere it is announced as `Event::Declared`; `Hold`; any
  other action is rejected. Wind and rocks are not modelled (test maps have no rocks).
- Rival Ships sit still on their corners, never write, and occupy their cells.
- Waits at most a few seconds for the Ship's thread to return (a stall fails the test) and
  re-raises its panic.
- Returns a `Report`: how the game ended, Islands moored at, cells declared, rejections, timeouts.

## Tests (acceptance criteria of #13)
- Two Islands whose Clues only together leave one cell: the Ship moors at both, declares
  once, on the Treasure, and wins.
- Rivals that ignore it completely: it still wins; silent Islands (no Clue): the game reaches
  the round cap cleanly.
- Inbox flooded every round with invented/contradictory Clues: it still wins, never declares
  a wrong cell.
- Non-default `Params` (hull, round cap, deadline, vision): it wins; with a tiny round cap it
  stops cleanly at the cap.
