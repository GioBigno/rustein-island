# Plan: readapt the `runner.rs` tests to `ShipChannelManager` and `RusteinShip`

Commit 0b4eabc made `run_ship` private behind `RusteinShip` (WG `ShipTrait`) and replaced the
two crossbeam endpoints with the WG `ShipChannelManager`. The tests (by the current git user)
no longer compile. Only the `tests` module changes.

- Build the endpoints with Common_Code's `ChannelGenerator` for one Ship: the Ship gets a
  `ShipChannelManager`, the test keeps the raw Admiralty-side `tx`/`rx`, so it can close one
  direction and still read the other.
- Port `run`, the closed-channel tests and the `play_round` test to it; drop `drain`.
- New: a `Submit` that finds the channel full is dropped and the Ship keeps playing
  (capacity-1 channel, `play_round` twice).
- New: `RusteinShip::run` plays the game, drops its endpoints, and a second call does nothing.
