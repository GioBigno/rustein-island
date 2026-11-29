# Implementation Plan

## Goal
Fix Clippy errors (unused imports and redundant field names) and typos in `crates/chart/src/lib.rs` so the workspace passes `cargo fmt`, `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`, and `cargo test --workspace`.

## Changes
1. **`crates/chart/src/lib.rs`**:
   - Remove unused imports `Round`, `ShipId`, and `TurnToken` from `ap_2026_common_code::shared`.
   - Replace redundant struct field initializers `Cell { q: -r, r: r }` and `Cell { q: 0, r: r }` with `Cell { q: -r, r }` and `Cell { q: 0, r }`.
   - Fix typos:
     - `"bombard_range must be less than or equals to vision_range"` -> `"bombard_range must be less than or equal to vision_range"`.
     - Remove stray extra space in `Chart::map` doc comment (`///  and never changes...` -> `/// and never changes...`).
     - Fix comment spelling `vertecies` -> `vertices`.

## Validation
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`
- `cargo test --workspace`
