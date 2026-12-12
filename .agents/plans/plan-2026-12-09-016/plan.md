# Plan: tests for `crates/ship/src/runner.rs`

Add a `#[cfg(test)] mod tests` to `runner.rs` (authored by the current git user), without
changing the code under test.

## Approach
`run_ship` reads from an unbounded crossbeam channel, so each test preloads the Admiralty's
messages, drops the sender and runs `run_ship` on the test thread: it returns either on
`GameOver` or on `ChannelClosed` once the queue is drained. No threads, no timeouts.
The map is a radius-5 sea of clear water, as in the `state` tests.

## Tests
`run_ship` (black box through the channels):
- sender closed before `Welcome` -> `ChannelClosed`, nothing sent;
- messages before `Welcome` are ignored (no `Submit` for them);
- `Welcome` with an id without a corner -> `InvalidWelcome`, nothing sent;
- every `RoundOpen` gets exactly one `Submit` with its round and token, `Hold`, empty outbox;
- `GameOver` returns its reason and nothing is sent for later messages;
- a second `Welcome`, `Rejected` and `RoundResult` (with inbox letters) do not stop the game;
- the Admiralty's receiver dropped -> `ChannelClosed` on the first `Submit`;
- the Ship drops its `Sender` on return (the Admiralty sees a disconnect).

`Ship` (internals):
- an afloat view copies round, position and hull into the state;
- `Moored` + moored view sets `moored_at`, an unmoored view clears it;
- `Answered(Respond)` records the Clue, `NothingMore` marks full strength;
- a contradictory Clue leaves candidates unchanged;
- `Declared` removes the cell from the candidates;
- a `Sunk` view and a stale view leave the state unchanged.

Helpers: `time_budget` is 80% of the deadline and does not overflow at `u32::MAX`;
`summary` names the Welcome's ship and counts inbox letters.
