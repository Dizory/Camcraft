//! 2D Contour under the V2 path planner (#7774): the job's inputs for
//! `machining2d::contour_v2`, each option that the V2 planner does not
//! honour refused by name, and the mark that holds the post.
//! Provenance: our own design record `docs/decisions/7774-v2-contour.md`.

use crate::geo2d::{Loop, Region};
use crate::machining2d::{self, ContourParams, GenError, Side, V2_CONTOUR, WallPass};

use super::selection::SelectionGeometry;

/// The note of a V2 path. The post refuses an operation whose path holds
/// it, until the switch PR of the kind (**Path kernel on main**).
pub const V2_EXPERIMENTAL: &str = "experimental (DEBUGGING V2 PATHS):";

/// The options of the operation that live outside [`ContourParams`].
pub(super) struct Extras<'a> {
    pub floor_stock: f64,
    pub tilted: bool,
    pub yawed: bool,
    pub finish: bool,
    pub chain_overrides: usize,
    pub sketch: bool,
    pub boundary: bool,
    pub avoid: bool,
    pub flat_end_mill: bool,
    pub selection: Option<Result<SelectionGeometry, GenError>>,
    pub passes: &'a [WallPass],
}

fn refuse(what: &str) -> GenError {
    GenError::Invalid(format!("{V2_CONTOUR} {what} (turn DEBUGGING V2 PATHS off for the old planner)"))
}

/// The walls of the job: picked closed rings, cut on their inside.
fn walls(e: Extras<'_>, side: Side) -> Result<(Region, &[WallPass]), GenError> {
    let refused = [
        (e.floor_stock != 0.0, "does not plan floor stock yet: set it to 0"),
        (e.tilted, "does not plan a 3+2 tilt yet"),
        (e.yawed, "does not plan a rotated WCS yet"),
        (e.finish, "does not plan the finish sequence yet"),
        (e.chain_overrides > 0, "does not plan per-chain overrides yet"),
        (e.sketch, "does not plan a DXF sketch source yet"),
        (e.boundary, "does not plan Boundary settings (an open boundary too) yet"),
        (e.avoid, "does not plan 'Do not touch' items yet"),
        (!e.flat_end_mill, "plans a flat end mill only"),
    ];
    if let Some((_, what)) = refused.iter().find(|(yes, _)| *yes) {
        return Err(refuse(what));
    }
    let Some(selection) = e.selection else {
        return Err(refuse("plans picked closed walls only, not a whole model or the stock"));
    };
    let (loops, runs, auto): (Vec<Loop>, _, _) = selection?;
    if !runs.is_empty() {
        return Err(refuse("does not plan open chains yet"));
    }
    if loops.is_empty() {
        return Err(refuse("needs a picked closed wall"));
    }
    let inside = match side {
        Side::Inside => true,
        Side::Outside => false,
        Side::Auto => auto == machining2d::AutoSide::Inside,
    };
    if !inside {
        return Err(refuse("cuts the inside of walls only: an outside contour is not planned yet"));
    }
    Ok((Region::new(loops)?, e.passes))
}

/// The walls and the V2 path of one job.
pub(super) fn plan(cp: ContourParams, extras: Extras<'_>) -> Result<(Region, crate::cl::Toolpath), GenError> {
    let (walls, passes) = walls(extras, cp.side)?;
    let cp = ContourParams { side: Side::Inside, ..cp };
    let mut path = machining2d::contour_v2(&cp, &walls, passes)?;
    path.notes.push(format!(
        "{V2_EXPERIMENTAL} the path kernel planned this 2D Contour; it can be shown and simulated, and it cannot be posted"
    ));
    Ok((walls, path))
}
