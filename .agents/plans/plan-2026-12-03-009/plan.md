# Plan: tests for `ShipState::new` and `ShipState::update`

Add unit tests to the `tests` module of `crates/ship/src/state.rs`, without changing the code
under test:

- `new`: the six corners, invalid ids, initial values taken from the arguments, `NoCandidates`.
- `update`: every field copied, mooring recorded as a visit, an Island record kept across visits,
  same round accepted, older round rejected with the state unchanged.
