# Result

## Changes
- `pathfinding.rs`: `neighbors` takes the wind as a parameter; `plan` caches it
  per round; tests use a `successors` helper; new test
  `plan_survives_a_huge_rock_penalty`.
- `cargo fmt --all` also reformatted `navigation.rs` (formatting only).
- The pending saturating-arithmetic changes were already in the working tree.

## Validation
- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`: passed.
- `cargo test --workspace`: passed (49 ship, 37 chart).
- `cargo doc -p rustein-island-ship --no-deps`: no warnings.

## Questions and answers
- Q: does `wind_at` cope with `Round::MAX`, as the `successors` helper would
  call it in `neighbors_is_empty_when_the_round_would_overflow`?
- A: yes. It generates only block `round / 30` (about 143 million at most), so
  `block_number + 1` cannot overflow; the test passes.
