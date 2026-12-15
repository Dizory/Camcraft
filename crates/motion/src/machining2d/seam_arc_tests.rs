//! #7026: the seam of a closed ring inside a corner arc run. Provenance:
//! analytic fixtures - a 44 x 20 rectangle grown by a 6 mm cutter radius,
//! its corners cut into chords whose vertices lie on the true circle.

use super::*;
use crate::machining2d::arcs::fit_arcs_sided;

const R: f64 = 6.0;
const TOL: f64 = 0.01;
/// Chords per quarter corner: a 6.43 degree chord, sagitta 0.0094 mm (under `TOL`).
const K: usize = 14;
/// A climb outside ring walks clockwise: the air is left of travel.
const AIR_LEFT: Option<bool> = Some(true);

/// The vertices of corner `c` from angle `a0` a quarter turn clockwise, both ends included.
fn corner(c: Point2, a0: f64) -> Vec<Point2> {
    (0..=K)
        .map(|i| {
            let a = a0 - std::f64::consts::FRAC_PI_2 * i as f64 / K as f64;
            Point2::new(c.x + R * a.cos(), c.y + R * a.sin())
        })
        .collect()
}

/// The grown ring, clockwise, without its closing vertex; the corner at
/// (44, 0) is last, so `ring()[len - 2]` is the vertex one chord before (44, -6).
fn ring() -> Vec<Point2> {
    use std::f64::consts::{FRAC_PI_2, PI};
    let mut v = corner(Point2::new(0.0, 0.0), -FRAC_PI_2); // (0,-6) .. (-6,0)
    v.extend(corner(Point2::new(0.0, 20.0), PI)); // (-6,20) .. (0,26)
    v.extend(corner(Point2::new(44.0, 20.0), FRAC_PI_2)); // (44,26) .. (50,20)
    v.extend(corner(Point2::new(44.0, 0.0), 0.0)); // (50,0) .. (44,-6)
    v
}

/// `pts` as a closed walk from vertex `s`: the seam repeated at the end.
fn from(pts: &[Point2], s: usize) -> Vec<Point2> {
    let n = pts.len();
    (0..=n).map(|k| pts[(s + k) % n]).collect()
}

/// How far a straight chord from `a` to `b` comes inside the circle of
/// radius `R` about `c`: `R` less the distance of `c` to the chord.
fn sink(a: Point2, b: Point2, c: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((c.x - a.x) * dx + (c.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    R - (c.x - a.x - dx * t).hypot(c.y - a.y - dy * t)
}

#[test]
fn a_seam_one_chord_before_a_corner_arc_ends_cuts_that_chord_as_the_arc() {
    let pts = ring();
    let seam = pts.len() - 2;
    let poly = from(&pts, seam);
    let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
    // The defect: the fit leaves the corner's last chord a line, 9.4 um inside the circle.
    let c = Point2::new(44.0, 0.0);
    assert!(dist(poly[1], Point2::new(44.0, -6.0)) < 1e-9);
    assert_eq!(fit[0], Seg::Line(vec![poly[1]]));
    let before = sink(poly[0], poly[1], c);
    assert!((before - 0.009_438).abs() < 1e-5, "the old chord sank {before}");
    let walk = wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT);
    let Seg::Arc { center, ccw, to } = walk[0] else {
        panic!("the seam's first move is an arc: {:?}", walk[0]);
    };
    assert!(dist(center, c) < 1e-6, "the arc keeps the corner's circle: {center:?}");
    assert!(!ccw, "the arc runs clockwise with the ring");
    assert_eq!(to, poly[1]);
    assert!((dist(poly[0], center) - R).abs() < 1e-6, "the arc stands on the circle, it sinks nothing");
    assert_eq!(&walk[1..], &fit[1..], "the rest of the walk is unchanged");
}

#[test]
fn a_seam_at_the_end_of_a_corner_arc_keeps_its_straight_first_move() {
    // Hostile: the first chord is the straight wall; no circle holds it.
    let pts = ring();
    let poly = from(&pts, pts.len() - 1);
    let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
    assert!(dist(poly[1], Point2::new(0.0, -6.0)) < 1e-9);
    assert_eq!(fit[0], Seg::Line(vec![poly[1]]));
    assert_eq!(wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT), fit);
}

#[test]
fn a_first_vertex_off_the_corner_circle_stays_a_chord() {
    // Hostile: the vertex after the seam stands 0.02 mm off the circle,
    // toward the part and toward the air; an arc there would lie about
    // a vertex the plan verified, so both stay chords.
    for off in [-0.02, 0.02] {
        let mut pts = ring();
        let n = pts.len();
        let c = Point2::new(44.0, 0.0);
        pts[n - 1] = Point2::new(44.0, -R - off);
        let poly = from(&pts, n - 2);
        let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
        assert!(matches!(fit[0], Seg::Line(_)), "off {off}: {:?}", fit[0]);
        let walk = wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT);
        assert_eq!(walk, fit, "off {off}: the chord stays, {:.4} mm inside", sink(poly[0], poly[1], c));
    }
}

#[test]
fn an_open_keep_is_unchanged() {
    // A tab window's keep is not a closed ring: its first chord is the
    // keep's own, also when the keep stops 1 um short of its start on
    // the same circle (a closed ring would wrap here, see the first test).
    let pts = ring();
    let mut poly = from(&pts, pts.len() - 2);
    let c = Point2::new(44.0, 0.0);
    let last = poly.len() - 1;
    let a = (poly[last].y - c.y).atan2(poly[last].x - c.x) + 1e-3 / R;
    poly[last] = Point2::new(c.x + R * a.cos(), c.y + R * a.sin());
    let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
    assert!(matches!(fit.last(), Some(Seg::Arc { .. })) && matches!(fit[0], Seg::Line(_)), "{fit:?}");
    assert_eq!(wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT), fit);
}

#[test]
fn the_sweep_reads_the_arc_sense() {
    let (o, a, b) = (Point2::new(0.0, 0.0), Point2::new(1.0, 0.0), Point2::new(0.0, 1.0));
    assert!((sweep(a, b, o, true) - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert!((sweep(a, b, o, false) - 3.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!(sweep(a, a, o, true), 0.0);
}
