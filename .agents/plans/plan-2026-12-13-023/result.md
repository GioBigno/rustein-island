# Result: integration tests for `RusteinShip` (issue #13)

## Changes
- `crates/ship/tests/common/mod.rs` (new): the helpers.
  - `play(&Scenario) -> Report`: a stub Admiralty on the real WG channels
    (`generate_all_channel_managers`), with `RusteinShip::run` on its own thread. It plays up
    to `round_cap` rounds with the `round_deadline_ms` deadline and applies Move / Moor /
    AskClue / Declare / Hold (anything else is rejected). Rivals sit on their corners and
    never act. It fails the test if the Ship panics (re-raised), hangs up early, or does not
    return within 5 s of `GameOver`.
  - `Scenario`, `Report`, `Ending`, `two_islands()` (two Islands whose `Within` Clues leave only
    the Treasure when combined), `two_island_map()`, `params()`, `all_rivals()`, `lying_letters()`.
  - `shortcut:` no wind, rocks, vision range or hull damage in the stub.
- `crates/ship/tests/rustein_ship.rs` (new): six tests, one or more per acceptance criterion:
  visits both Islands, narrows to the Treasure and wins; wins when every rival ignores it;
  Islands without Clues end cleanly at the round cap; wins when flooded with 50 lying letters a
  round; wins with non-default `Params`; stops cleanly at a round cap of 2.
- `common/mod.rs` cannot hold the tests themselves: Cargo does not build `tests/common/mod.rs`
  as a test target, so they are in `rustein_ship.rs`, which does `mod common;`.

## Validation
- `cargo fmt --all -- --check`: passes.
- `cargo test -p rustein-island-ship`: passes, run three times (124 unit + 6 integration).
- `cargo clippy -p rustein-island-ship --test rustein_ship -- -W clippy::pedantic -D warnings`: clean.
- A throwaway probe confirmed that the two-Island game is won in round 18 after mooring at both
  Islands, and that with only one Island's Clue it reaches the round cap: both Clues are needed.

## Questions and answers
None.
