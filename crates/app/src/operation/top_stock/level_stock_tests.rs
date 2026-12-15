//! #6555 (S2): pins of the box the level read takes - each move grown by
//! the tool's radius, an XY arc's whole circle, no box for no move.

use super::*;
use crate::cl::{MoveKind, PathBuilder};
use crate::geometry::Point3;

fn bounds(r: &Region) -> (Point2, Point2) {
    r.bounds().expect("bounds")
}

#[test]
fn the_swept_box_holds_each_move_grown_by_the_tool_radius() {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
    b.push(MoveKind::Feed, Point3::new(10.0, 4.0, 5.0), Some(100.0));
    let (lo, hi) = bounds(&swept_box(&b.finish(), 2.0).expect("a box"));
    assert_eq!((lo.x, lo.y, hi.x, hi.y), (-2.0, -2.0, 12.0, 6.0));
}

#[test]
fn an_xy_arc_counts_its_whole_circle_and_no_move_gives_no_box() {
    let mut b = PathBuilder::new(Point3::new(10.0, 0.0, 5.0));
    b.push_arc(MoveKind::Feed, Point3::new(-10.0, 0.0, 5.0), Some(100.0), Point2::new(0.0, 0.0), true);
    let path = b.finish();
    assert!(path.moves.iter().any(|m| m.arc.is_some()), "the half circle stays an arc");
    let (lo, hi) = bounds(&swept_box(&path, 1.0).expect("a box"));
    assert!(hi.y >= 11.0 - 1e-9 && lo.y <= -11.0 + 1e-9, "the bulge counts: {lo:?} {hi:?}");
    assert!(swept_box(&Toolpath::new(Vec::new()), 1.0).is_none());
}
