# Plan: tests for `Display` on `StateError`

Add unit tests to the `tests` module of `crates/ship/src/state.rs`, without changing the code
under test: each message carries the values of its variant, and every message is non-empty,
distinct, starts in lowercase and has no final full stop.
