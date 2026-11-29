# Implementation Plan: Unit Tests for `Chart::is_clear_water_connected`

## Goal
Add comprehensive unit tests for `Chart::is_clear_water_connected` in `crates/chart/src/lib.rs` covering connected layouts, disconnected layouts across all impassable terrain types, non-traversal guarantees, and edge cases.

## Planned Test Cases
Add a small helper `clear_disc(radius: u32) -> BTreeMap<Cell, Terrain>` inside `mod tests` and the following tests:

1. `is_clear_water_connected_accepts_all_clear_disc`
   - A full `Terrain::Clear` disc (e.g., radius 3) returns `true`.
2. `is_clear_water_connected_accepts_single_clear_cell`
   - A map containing only one `Terrain::Clear` cell (and optionally surrounded by non-clear cells) returns `true`.
3. `is_clear_water_connected_rejects_empty_and_no_clear_maps`
   - Empty `BTreeMap` returns `false`.
   - Map with only non-clear terrain (`Terrain::Rock`, `Terrain::Cliff`, `Terrain::Island`) returns `false`.
4. `is_clear_water_connected_accepts_map_with_non_blocking_obstacles`
   - A disc containing `Terrain::Island`, `Terrain::Cliff`, and `Terrain::Rock` cells that leave all `Terrain::Clear` cells in a single connected component returns `true`.
5. `is_clear_water_connected_rejects_pocket_enclosed_by_rocks`
   - Surrounding the origin `(0, 0)` with `Terrain::Rock` on all 6 neighbours isolates `(0, 0)` from the rest of the disc and returns `false`.
6. `is_clear_water_connected_rejects_pocket_enclosed_by_land`
   - Surrounding the origin `(0, 0)` with `Terrain::Island` and `Terrain::Cliff` on all 6 neighbours isolates `(0, 0)` and returns `false`.
7. `is_clear_water_connected_rejects_pocket_enclosed_by_mixed_rock_and_land`
   - Surrounding `(0, 0)` with a mix of `Terrain::Rock`, `Terrain::Cliff`, and `Terrain::Island` returns `false`.
8. `is_clear_water_connected_does_not_traverse_rock_or_land_bridges`
   - Two `Terrain::Clear` cells separated by a single `Terrain::Rock`, `Terrain::Cliff`, or `Terrain::Island` cell (no alternate clear path) returns `false` for each impassable terrain variant.
9. `is_clear_water_connected_rejects_clear_wall_split_across_disc`
   - A line of obstacles bisecting a disc from edge to edge splits the remaining clear water into two multi-cell components and returns `false`.

## Validation
- `cargo test -p rustein-island-chart`
- `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`
- `cargo fmt --all -- --check`
