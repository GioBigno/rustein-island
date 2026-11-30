# Implementation Plan: Tests for `insert_islands()` and `insert_terrain()`

## Goal
Add comprehensive unit tests for `Chart::insert_islands` and `Chart::insert_terrain` in `crates/chart/src/lib.rs`, covering normal behavior, invariants, edge cases, failure paths, and determinism.

## Planned Test Cases

### Unit tests for `Chart::insert_islands`
1. `insert_islands_zero_count_is_noop`
   - Requesting `0` islands returns `true` and leaves `sea` and `reserved` unchanged (including on an empty `sea` and when all cells are reserved).
2. `insert_islands_places_exact_connected_islands_within_size_bounds`
   - Across multiple seeds on a radius-5 clear disc with reserved corners, placing 4 islands returns `true`, assigns sequential IDs `IslandId(0..4)`, sizes every island within `MIN_ISLAND_SIZE..=MAX_ISLAND_SIZE`, and ensures each island's footprint is connected via hex neighbours.
3. `insert_islands_keeps_islands_non_adjacent_and_updates_reserved`
   - Verifies that no two distinct islands share a hex neighbour, that all initial `reserved` entries are preserved, and that every placed island cell and all of its neighbours are inserted into `reserved`.
4. `insert_islands_respects_reserved_and_existing_non_clear_terrain`
   - Verifies that `insert_islands` never overwrites initially `reserved` cells or existing `Terrain::Cliff` / `Terrain::Rock` / `Terrain::Island` cells.
5. `insert_islands_truncates_growth_when_pocket_is_constrained`
   - On a map where the only unreserved `Clear` cells form an isolated 1-cell pocket (and separately a 2-cell pocket), verifies across many seeds that `insert_islands(..., 1, ...)` succeeds and places only within the pocket without spilling into reserved or non-clear cells.
6. `insert_islands_returns_false_when_no_unreserved_clear_cells_available`
   - Returns `false` on an empty `sea`, when all `Clear` cells are reserved, when no `Clear` cells exist, and when requesting more islands than can fit with non-adjacency spacing (e.g., 2 islands in a single isolated cell or 10 islands in a radius-3 disc with reserved corners).
7. `insert_islands_is_deterministic_for_same_rng_seed`
   - Two calls with identical inputs and RNG seed produce identical `sea`, `reserved`, and return value.

### Unit tests for `Chart::insert_terrain`
8. `insert_terrain_zero_count_is_noop`
   - Requesting `0` cells returns `true` and leaves `sea` unchanged, even when `sea` is empty or has no available clear cells.
9. `insert_terrain_places_exact_count_of_requested_terrain`
   - Places the exact requested number of `Terrain::Cliff` and `Terrain::Rock` cells (including filling the exact available capacity), leaving remaining clear cells untouched.
10. `insert_terrain_respects_reserved_and_preserves_existing_terrain`
    - Never overwrites cells in `reserved` or existing non-`Clear` cells (`Terrain::Island`, `Terrain::Cliff`, `Terrain::Rock`).
11. `insert_terrain_returns_false_and_leaves_sea_unchanged_when_insufficient_space`
    - Returns `false` and does not mutate `sea` when `sea` is empty, when `count == availables.len() + 1`, or when reserved/non-clear cells reduce available capacity below `count`.
12. `insert_terrain_is_deterministic_for_same_rng_seed`
    - Two calls with identical inputs and RNG seed produce identical `sea` and return value.

## Validation
- `cargo test -p rustein-island-chart`
- `cargo clippy --workspace --all-targets -- -W clippy::pedantic -D warnings`
- `cargo fmt --all -- --check`
