//! The 3D Finish raster dispatch for the boundary pass (#5591) and the
//! picked start and exit corners (#3329), with the cover law asked again
//! after the area clip.
//!
//! Provenance: our own wiring of the operation's params to the motion
//! crate's planners; a finishing pass along the machining boundary is the
//! textbook vocabulary of any CAM manual's 3D finishing chapter. No vendor
//! material consulted.

use std::cell::Cell;

use super::finish_clip::Edges;
use super::*;
use crate::cl::Toolpath;
use crate::geometry::Triangle;

/// The boundary pass is on for these params.
pub(super) fn on(params: &OpParams) -> bool {
    matches!(params, OpParams::Finish3D { boundary_pass: true, .. })
}

/// The Parallel raster with the boundary pass, or with the picked corners
/// of `seam` (their ends go to `seamed_ends`). The boundary pass rides the
/// plain Parallel raster: a start or exit pick would move the corner it
/// starts at, so the two together are refused by name. `clip` is the
/// centre area that the path is clipped to below, when one exists.
pub(super) fn raster(
    params: &OpParams,
    drive: &[Triangle],
    fp: &Finish3DParams,
    direction_angle: f64,
    seam: &finishing3d::RasterSeam,
    seamed_ends: &Cell<Option<finishing3d::RasterEnds>>,
    clip: Option<&Region>,
) -> Result<Toolpath, GenError> {
    let OpParams::Finish3D { feed, boundary_pass, boundary_feed, .. } = params else {
        return Err(GenError::Invalid("3D Finish params expected".into()));
    };
    if *boundary_pass && !seam.is_empty() {
        return Err(GenError::Invalid(
            "the 3D Finish boundary pass starts at the raster's own first corner - clear the start and exit points, or turn the boundary pass off".into(),
        ));
    }
    if *boundary_pass {
        let feed = boundary_feed.unwrap_or(*feed);
        let (t, plan) = finishing3d::parallel_with_boundary_plan(drive, fp, direction_angle, feed)?;
        // The clip below may cut the pass and the lines: the cover law is asked again of what it leaves.
        if let Some(c) = clip {
            cover(&plan, c)?;
        }
        return Ok(t);
    }
    let (t, ends) = finishing3d::finish_seamed(drive, fp, direction_angle, seam)?;
    seamed_ends.set(ends);
    Ok(t)
}

/// The boundary pass held to its lines again after the clip to `allow`.
/// The plan's pass and lines are cut by the clip's own segment law
/// ([`Edges::clip`]), so they are the cuts that `finish_clip::clip_path`
/// keeps. What is left of the pass must cover what is left of the lines,
/// the ends that the clip makes included, or the operation is refused by
/// name.
pub(super) fn cover(plan: &finishing3d::BoundaryPlan, allow: &Region) -> Result<(), GenError> {
    let edges = Edges::of(allow);
    let keep = |a: Point2, b: Point2| -> Vec<(Point2, Point2)> {
        let pieces = edges.clip(allow, Point3::new(a.x, a.y, 0.0), Point3::new(b.x, b.y, 0.0));
        pieces.into_iter().map(|(p, q)| (Point2::new(p.x, p.y), Point2::new(q.x, q.y))).collect()
    };
    plan.uncovered_within(&keep).map_or(Ok(()), |why| Err(GenError::Invalid(why)))
}
