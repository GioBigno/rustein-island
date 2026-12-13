# Plan: readapt the `runner.rs` tests to the WG messages and views

Commit 03d77c0 moved the runner from `crate::protocol` to Common_Code's `messages` and `views`,
and 0870793 made it decide with `brain::decide`. The tests in `runner.rs` (written by the current
git user in cd19a55) no longer compile. Only the `tests` module changes.

- `Welcome` is now a struct variant of `AdmiraltyToShip<DefaultMap>`; `Ship::new` takes the
  message, so add a test that it refuses any other message.
- `ShipView` has `ship_position: Box<ShipInfo<Cell>>` and no `view`: add a test-only
  `KeyedSource` that sees no ship (Common_Code exports no concrete one).
- `Rejected` is gone: the rejection now arrives in `RoundResult::rejected`.
- `RoundResult` has no view: the mooring test applies the view separately.
- The action is no longer always `Hold`: run tests check round, token and empty outbox; one
  test checks that the action sent is `decide` on the state after the view.
- `Outcome` is now an enum: `GameOver` uses `outcome: None`.
