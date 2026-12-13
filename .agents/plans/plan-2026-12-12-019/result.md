# Result: readapt the `runner.rs` tests to the WG messages and views

## Changes
- `crates/ship/src/runner.rs`: the `tests` module was rewritten for the WG types; the code
  under test is unchanged.
  - Builders now produce `AdmiraltyToShip<DefaultMap>` (struct-variant `Welcome`, `RoundResult`
    with `rejected`, `GameOver` with `outcome: None`).
  - `Unseen`, a test-only `KeyedSource` in which no Ship is in sight, fills
    `ShipView::ship_position` (Common_Code exports no concrete source).
  - Run tests check round, token and an empty outbox of every `Submit`, not the action, which
    now comes from `brain::decide`; `round_open_view_is_applied_before_deciding` checks the
    action equals `decide` on the state after the view.
  - The rejection test sends `RoundResult { rejected: Some(..) }` instead of `Rejected`.
  - The mooring test applies the view separately, since `RoundResult` has no view.
  - New: `ship_is_built_only_from_welcome` (`Ship::new` refuses other messages).

## Validation
- `cargo fmt --all -- --check`: passes.
- `cargo test --workspace`: passes (122 tests in the ship crate, 20 of them in `runner`).
- `cargo clippy -p rustein-island-ship --all-targets -- -W clippy::pedantic -D warnings`: no
  findings in `runner.rs`; still fails on four pre-existing `clippy::assert_is_empty` findings
  in the `pathfinding.rs` tests of another author, left alone.

## Questions and answers
None.
