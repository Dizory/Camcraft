//! The passes of earlier operations that the V2 path planner reads as the
//! cleared material of a 2D Contour (#7774): the cached cutting paths of
//! the operations ahead in this setup, with a flat end mill of the same
//! diameter, each path raised to the column that it surely removed
//! ([`super::credit`]). Provenance: our own design record
//! `docs/decisions/7774-v2-contour.md`; no vendor material.

use flecs_ecs::prelude::World;

use crate::machining2d::WallPass;
use crate::tools::ToolKind;

/// The passes ahead of `name` that can prove a wall of a tool of radius
/// `tool_r` cleared. A suppressed operation is left out (its cut is not
/// made), as is each tool that is not a flat end mill of this diameter,
/// and each operation with no current path on record. Another setup's
/// cuts are not read.
#[must_use]
pub fn wall_passes(world: &World, name: &str, setup: Option<&str>, tool_r: f64) -> Vec<WallPass> {
    let ahead = super::ahead::ahead_of(world, name, setup, true);
    let flat = |op_name: &str| {
        crate::model::find_by_name(world, op_name)
            .and_then(|e| crate::model::operation_of(world, &e))
            .filter(|op| !op.suppressed)
            .and_then(|op| crate::model::find_by_name(world, &op.tool))
            .and_then(|t| crate::model::tool_of(world, &t))
            .is_some_and(|t| t.kind == ToolKind::EndMill && (t.diameter * 0.5 - tool_r).abs() <= 1e-6)
    };
    ahead
        .into_iter()
        .filter(|a| a.cut && a.nose.is_none() && a.corner.is_none() && !a.ball && !a.drill && flat(&a.name))
        .map(|a| WallPass { moves: a.moves, leave: a.leave })
        .collect()
}
