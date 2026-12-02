#![allow(unused_imports, unused_variables, dead_code, clippy::needless_pass_by_value)]
use std::collections::BTreeSet;

use ap_2026_common_code::geometry::{Cell, Map, Terrain};
use ap_2026_common_code::shared::{Round, Seed};

use crate::pathfinding::{Action, PlanEnv, State, plan};

/// How many rounds ahead `next_step` plans. A bound keeps the search finite
/// when the target is unreachable.
const HORIZON: Round = 64;

/// The cell the Ship should move to this round to get closer to `to`, or
/// `None` if it should not move.
///
/// Land, cliffs and cells outside the map are never entered. Rocks are
/// entered only if the detour costs more than `rock_cost`. Cells in
/// `occupied` are avoided for the next round only: rivals are expected to
/// move, so the caller replans every round.
///
/// Returns `None` if `from == to`, if the best plan is to stay put, or if
/// `to` cannot be reached within `HORIZON` rounds.
///
/// # Panics
///
/// Panics in the cases listed for `plan`.
pub fn next_step(
    map: &impl Map,
    from: Cell,
    to: Cell,
    current_round: Round,
    weather_seed: Seed,
    occupied: &BTreeSet<Cell>,
    rock_cost: u32,
) -> Option<Cell> {
    todo!()
}

/// The water cells next to any of `island_cells`: where a Ship can moor.
/// The result is sorted, so iteration is deterministic.
pub fn anchorage_cells(map: &impl Map, island_cells: impl IntoIterator<Item = Cell>) -> BTreeSet<Cell> {
    todo!()
}

/// The hex distance from `from` to the nearest of `anchorages`, or `None`
/// if there are none. A lower bound on the real path length: it ignores
/// wind, rocks and other Ships.
#[must_use]
pub fn anchorage_distance(from: Cell, anchorages: &BTreeSet<Cell>) -> Option<u32> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
}
