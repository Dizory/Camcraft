//! The silhouette loops a declared hole stands over (#5189): an opening under a hole is not a wall of it. Our own design; elementary plane geometry (point to segment, point in triangle).

use super::*;
use crate::geo2d::point_segment_distance;

/// How far past a hole's own mouth and floor planes a facet must reach
/// before it stands IN the hole, mm: the mouth's face and the floor's
/// lie on those planes and are no part of the hole's inside.
const PLANE_SLACK: f64 = 1e-3;

/// How far inside the declared radius a round wall must sit before it is
/// a coaxial opening, mm (#7027). The Y plate's 5.5 mm hole is 1.75 mm
/// inside its 9 mm counterbore. A model hole declared 0.5 mm large is
/// still that hole, and it keeps the loop under the floor (#5189).
const OPENING_INSET: f64 = 0.75;

/// Whether silhouette loop `l` is an opening UNDER declared hole `h`
/// and never a wall of it (#5189): `l` lies inside the hole's own
/// circle, and no part material stands inside the hole. A round wall at
/// least [`OPENING_INSET`] inside that circle, facing the axis, is the
/// same opening (#7027): the cutter finishing the declared hole covers it.
///
/// The silhouette (`slice::project`) is a union of `FOOTPRINT_SAMPLES`
/// evenly spaced sections, so material thinner than their spacing can
/// fall between two of them. A blind hole whose floor is that thin,
/// standing over an opening lower in the part (a hole from the other
/// side, a cavity), then shows the lens the two share as open - and the
/// lower opening's edge crosses the declared hole. The gouge law reads
/// every region edge of a containment kind as a wall, so it convicted a
/// tool that fits the hole of cutting a wall that stands under the
/// hole's floor.
///
/// The mesh answers what the sampled silhouette cannot. A wall the tool
/// can meet reaches inside the hole: a D-bore's flat, a boss, the wall
/// of a model hole narrower than the declared one. When no facet does, a
/// loop inside the circle bounds air below the floor, and the solid law
/// reads the floor itself off the mesh. A coarse import can also leave
/// a narrower round wall standing up through the declared hole (#7027).
/// That wall is the opening when it faces the axis and sits at least
/// [`OPENING_INSET`] inside the declared radius. A wall closer than that
/// is the declared hole itself. A flat, a boss or an outward face is
/// steel. Fails closed: a loop that leaves the circle, or a hole such
/// material stands in, keeps its loops as before.
pub(super) fn opens_under(l: &Loop, h: Hole, facets: &[Triangle]) -> bool {
    let tol = rim_tol(h);
    let pts = l.points();
    let within = |p: &Point2| (p.x - h.xy.x).hypot(p.y - h.xy.y) <= h.radius + tol;
    !pts.is_empty() && pts.iter().all(within) && airy(h, facets)
}

/// Whether hole `h` has no material standing in it, or only a round
/// coaxial opening (#7027). A silhouette edge that dips into such a
/// hole is not a wall of it. An unreadable hole is not airy: nothing
/// is dropped and nothing is moved.
pub(super) fn airy(h: Hole, facets: &[Triangle]) -> bool {
    interior(h).is_some() && (!stands_in(h, facets) || round_opening(h, facets))
}

/// The rim law's own band about a declared circle (`rim_is`).
fn rim_tol(h: Hole) -> f64 {
    (0.02 * h.radius).max(0.1)
}

/// Whether a facet reaches inside hole `h`: nearer its axis than the
/// wall less the rim band, between its floor and its mouth. Read wide -
/// the facet's whole Z span against the hole's, its whole XY shadow
/// against the circle - so a leaning facet that only passes the hole
/// counts as standing in it: the error keeps a loop, never drops one.
fn stands_in(h: Hole, facets: &[Triangle]) -> bool {
    let Some((r, lo, hi)) = interior(h) else {
        return true; // no hole to read: nothing is dropped
    };
    facets.iter().any(|t| facet_stands(t, h.xy, r, lo, hi))
}

/// The open band of `h`: inside the rim, strictly between floor and mouth.
/// `None` when the hole cannot be read.
fn interior(h: Hole) -> Option<(f64, f64, f64)> {
    let r = h.radius - rim_tol(h);
    let (lo, hi) = (h.floor_z + PLANE_SLACK, h.entry_z - PLANE_SLACK);
    (r > 0.0 && lo < hi && h.xy.x.is_finite() && h.xy.y.is_finite()).then_some((r, lo, hi))
}

/// Whether `t` reaches the open band: its Z span meets `(lo, hi)` and its
/// XY shadow comes inside radius `r`. A non-finite facet fails every
/// comparison and counts as standing in.
fn facet_stands(t: &Triangle, c: Point2, r: f64, lo: f64, hi: f64) -> bool {
    let (z0, z1) = (t.a.z.min(t.b.z).min(t.c.z), t.a.z.max(t.b.z).max(t.c.z));
    !(z1 <= lo || z0 >= hi) && shadow_within(t, c, r)
}

/// Whether the XY shadow of `t` comes nearer `c` than `r`: `c` inside the
/// shadow, or a side of it within `r`. A vertical facet's shadow is its
/// sides alone.
fn shadow_within(t: &Triangle, c: Point2, r: f64) -> bool {
    let p = [Point2::new(t.a.x, t.a.y), Point2::new(t.b.x, t.b.y), Point2::new(t.c.x, t.c.y)];
    let side = |a: Point2, b: Point2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let s = [side(p[0], p[1]), side(p[1], p[2]), side(p[2], p[0])];
    let covers = s.iter().all(|v| *v > 0.0) || s.iter().all(|v| *v < 0.0);
    // A distance that is not a number reads as near: the error keeps a loop.
    covers
        || (0..3).any(|k| {
            let d = point_segment_distance(c, p[k], p[(k + 1) % 3]);
            d < r || d.is_nan()
        })
}

/// Whether every facet standing inside `h` is a round wall of a coaxial
/// opening (#7027): its normal faces the axis, and its sagitta about the
/// axis is at most the wall law's (`verify::hole_is_round`). The hole's
/// own wall sits outside this band. A flat, a boss, a shelf or an outward
/// face is not an opening, and then nothing is dropped.
fn round_opening(h: Hole, facets: &[Triangle]) -> bool {
    let Some((r, lo, hi)) = interior(h) else {
        return false;
    };
    let c = [h.xy.x, h.xy.y];
    let mut any = false;
    for t in facets {
        if !facet_stands(t, h.xy, r, lo, hi) {
            continue;
        }
        any = true;
        // The declared hole's own wall may sag into this band (#1205).
        // That chord is not an opening, and it is not a reason to keep one.
        if own_wall(t, c, h.radius) {
            continue;
        }
        // #5189: a wall within [`OPENING_INSET`] of the declared radius is
        // the hole the op named, not the opening a counterbore bore covers.
        let limit = h.radius - OPENING_INSET;
        let rad = |p: Point3| (p.x - c[0]).hypot(p.y - c[1]);
        let deep = [t.a, t.b, t.c].iter().all(|p| p.x.is_finite() && p.y.is_finite() && rad(*p) <= limit);
        if deep && wall_faces_axis(t, c) && verify::hole_is_round(std::slice::from_ref(t), c, h.radius, lo, hi) {
            continue;
        }
        return false;
    }
    any
}

/// Whether every vertex of `t` lies on or outside the declared circle
/// less [`verify::WALL_SAG`]: the hole's own wall, not an inner opening.
fn own_wall(t: &Triangle, c: [f64; 2], radius: f64) -> bool {
    let inner = radius - verify::WALL_SAG;
    let rad = |p: Point3| (p.x - c[0]).hypot(p.y - c[1]);
    [t.a, t.b, t.c].iter().all(|p| p.x.is_finite() && p.y.is_finite() && rad(*p) >= inner)
}

/// Whether `t` is a wall whose horizontal normal points toward `c`.
/// A floor, a lid, a sliver and an outward face do not.
fn wall_faces_axis(t: &Triangle, c: [f64; 2]) -> bool {
    let (a, b, d) = (t.a, t.b, t.c);
    let u = [b.x - a.x, b.y - a.y, b.z - a.z];
    let v = [d.x - a.x, d.y - a.y, d.z - a.z];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if !(len.is_finite() && len > 1e-12) || n[2].abs() > 0.1 * len {
        return false;
    }
    let g = [(a.x + b.x + d.x) / 3.0, (a.y + b.y + d.y) / 3.0];
    n[0] * (c[0] - g[0]) + n[1] * (c[1] - g[1]) > 0.0
}

#[cfg(test)]
mod tests {
    // Provenance: made-up boxes and cylinders, facets written by hand.
    use super::*;

    fn tri(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Triangle {
        Triangle { a: Point3::new(a[0], a[1], a[2]), b: Point3::new(b[0], b[1], b[2]), c: Point3::new(c[0], c[1], c[2]) }
    }

    /// A blind hole of radius 6 at the origin, mouth at z = 0, floor at -6.
    fn hole() -> Hole {
        Hole { xy: Point2::new(0.0, 0.0), radius: 6.0, entry_z: 0.0, floor_z: -6.0, through: false, stepped: false }
    }

    /// The hole's own skin: a wall panel on the circle, a floor facet on
    /// the floor plane and a face facet on the mouth plane.
    fn skin() -> Vec<Triangle> {
        vec![
            tri([6.0, 0.0, 0.0], [5.9, 1.08, 0.0], [6.0, 0.0, -6.0]),
            tri([-3.0, -3.0, -6.0], [3.0, -3.0, -6.0], [0.0, 3.0, -6.0]),
            tri([6.0, 0.0, 0.0], [20.0, 0.0, 0.0], [20.0, 9.0, 0.0]),
        ]
    }

    /// The lens a lower hole of radius 5.5 at (8, 0) shares with the
    /// declared circle: inside the circle, its left side well inside it.
    fn lens() -> Loop {
        Loop::new(vec![
            Point2::new(2.5, 0.0),
            Point2::new(3.3, -3.0),
            Point2::new(5.1, -3.1),
            Point2::new(6.0, 0.0),
            Point2::new(5.1, 3.1),
            Point2::new(3.3, 3.0),
        ])
        .expect("a simple loop")
    }

    #[test]
    fn a_loop_inside_a_clean_hole_is_an_opening_under_it() {
        assert!(opens_under(&lens(), hole(), &skin()));
    }

    #[test]
    fn a_wall_standing_in_the_hole_keeps_its_loop() {
        // A D-bore's flat at x = 4: a vertical panel inside the circle,
        // from the mouth to the floor.
        let mut f = skin();
        f.push(tri([4.0, -4.4, 0.0], [4.0, 4.4, 0.0], [4.0, 4.4, -6.0]));
        assert!(!opens_under(&lens(), hole(), &f));
        // A boss standing on the floor inside the circle keeps it too.
        let mut f = skin();
        f.push(tri([-1.0, -1.0, -3.0], [1.0, -1.0, -3.0], [0.0, 1.0, -3.0]));
        assert!(!opens_under(&lens(), hole(), &f));
    }

    /// A fine chord of a cylinder at r = 3, between the mouth and the floor.
    /// `inward` points the normal toward the axis.
    fn inner_chord(inward: bool) -> Triangle {
        let r = 3.0;
        let a = 0.04;
        let p = |ang: f64, z: f64| [r * ang.cos(), r * ang.sin(), z];
        let (u, v, w) = if inward {
            (p(-a, -0.5), p(a, -0.5), p(a, -5.0))
        } else {
            (p(a, -0.5), p(-a, -0.5), p(a, -5.0))
        };
        tri(u, v, w)
    }

    #[test]
    fn a_round_inner_wall_does_not_keep_the_loop() {
        // The declared hole's own skin, plus the round wall of a narrower
        // opening running through it (#7027). That wall is the opening.
        let mut f = skin();
        f.push(inner_chord(true));
        assert!(opens_under(&lens(), hole(), &f));
        // The same chord wound outward is a boss. The loop stays.
        let mut f = skin();
        f.push(inner_chord(false));
        assert!(!opens_under(&lens(), hole(), &f));
        // The declared hole's own coarse chord sags into the band. It is
        // not the opening, and it does not keep the opening's loop.
        let r = 6.0;
        let a = std::f64::consts::PI / 8.0;
        let p = |ang: f64, z: f64| [r * ang.cos(), r * ang.sin(), z];
        let mut f = skin();
        f.push(tri(p(-a, -0.2), p(a, -0.2), p(a, -5.5)));
        f.push(inner_chord(true));
        assert!(opens_under(&lens(), hole(), &f));
    }

    #[test]
    fn a_wall_half_a_millimetre_inside_the_declaration_keeps_the_loop() {
        // #5189: the model hole is 0.5 mm under the declared radius. That
        // wall is the hole, so the lens under the floor stays.
        let r = hole().radius - 0.5;
        let a = 0.04;
        let p = |ang: f64, z: f64| [r * ang.cos(), r * ang.sin(), z];
        let mut f = skin();
        f.push(tri(p(-a, -0.5), p(a, -0.5), p(a, -5.0)));
        assert!(!opens_under(&lens(), hole(), &f));
    }

    #[test]
    fn a_loop_that_leaves_the_circle_is_never_dropped() {
        let out = Loop::new(vec![Point2::new(2.5, 0.0), Point2::new(9.0, -3.0), Point2::new(9.0, 3.0)]).expect("a simple loop");
        assert!(!opens_under(&out, hole(), &skin()));
    }

    #[test]
    fn what_lies_under_the_floor_or_over_the_mouth_is_not_in_the_hole() {
        // The lower hole's wall, under the floor, and a facet above the
        // part: neither stands in the hole.
        let mut f = skin();
        f.push(tri([2.5, 0.0, -7.0], [2.6, 1.0, -7.0], [2.5, 0.0, -80.0]));
        f.push(tri([-1.0, -1.0, 5.0], [1.0, -1.0, 5.0], [0.0, 1.0, 5.0]));
        assert!(opens_under(&lens(), hole(), &f));
    }

    #[test]
    fn an_unreadable_hole_or_facet_drops_nothing() {
        let mut flat = hole();
        flat.floor_z = flat.entry_z;
        assert!(!opens_under(&lens(), flat, &skin()));
        let mut f = skin();
        f.push(tri([f64::NAN, 0.0, -3.0], [1.0, 0.0, -3.0], [0.0, 1.0, -3.0]));
        assert!(!opens_under(&lens(), hole(), &f));
    }
}
