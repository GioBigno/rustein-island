# Implementation Plan: `NextStep` and anchorage tests

All in `crates/ship/src/navigation.rs`.
- Add `pub enum NextStep { Arrived, Move(Cell), Hold, Unreachable }`; `next_step` returns it and its doc is updated. Its body stays `todo!()` and now documents that panic.
- Test `anchorage_cells` and `anchorage_distance` (read as "the two functions": the implemented ones).
- Validation: tests, fmt, clippy.
