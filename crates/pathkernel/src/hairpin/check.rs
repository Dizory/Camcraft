//! The sampled checks of a stroke (#4895 step b3, design 4.3 invariants): each point of a move is inside the clearing region, and has g at most the value of its front plus the tolerance.
use super::{Arc2, Move};
use crate::distance::DistanceField;
use crate::{Point2, Region, in_area, to_loops};

/// The spacing (mm) of the checks of the stage. The law samples the same moves at 0.05 mm against the closed form.
pub(super) const CHECK_STEP: f64 = 0.5;

/// A point this near (mm) to a wall is on the wall.
const WALL_TOUCH: f64 = 1.0e-5;

/// What a check found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Found {
    Leaves(Point2),
    Ahead(Point2),
}

/// The number of cells of an arc: each at most [`CHECK_STEP`] long.
fn cells(a: &Arc2) -> usize {
    ((a.len() / CHECK_STEP).ceil() as usize).clamp(1, 1_000_000)
}

/// The first point of `a` outside the region, or with g above `bound + tol` (or no g). The ends are checked for the region only, and g at the middle of each cell: the field has no stable g on a shadow ray, where two pieces of a front join (a path that grazes a wall vertex), and a front piece ends there.
pub(super) fn arc(area: &Region, field: &DistanceField, a: &Arc2, bound: f64, tol: f64) -> Option<Found> {
    let n = cells(a);
    for q in [a.point(0.0), a.point(1.0)] {
        if !in_area(area, q) {
            return Some(Found::Leaves(q));
        }
    }
    for i in 0..n {
        let q = a.point((i as f64 + 0.5) / n as f64);
        if !in_area(area, q) {
            return Some(Found::Leaves(q));
        }
        match field.g(q) {
            Some(g) if g <= bound + tol => {}
            // The field has no g on a wall edge itself (no root sees a point of the wall it touches).
            None if to_loops(q, area.loops()) <= WALL_TOUCH => {}
            _ => return Some(Found::Ahead(q)),
        }
    }
    None
}

/// The first finding over the moves except the cuts (the front is checked whole before the fit); the biarc is held to `next` (the front it joins), the others to `rho`.
pub(super) fn moves(area: &Region, field: &DistanceField, ms: &[Move], rho: f64, next: f64, tol: f64) -> Option<Found> {
    ms.iter()
        .filter(|m| m.kind() != super::MoveKind::Cut)
        .find_map(|m| arc(area, field, m.arc(), if m.kind() == super::MoveKind::Biarc { next } else { rho }, tol))
}
