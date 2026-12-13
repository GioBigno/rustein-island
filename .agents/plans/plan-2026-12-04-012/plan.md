# Plan: tests for `ShipState::eliminate_declared`

Add unit tests to the `tests` module of `crates/ship/src/state.rs`, without changing the code
under test: removing a candidate, ignoring a non-candidate (ruled out or off the map), refusing
the last candidate, and solving the Treasure by elimination.
