//! Which part of a near-flat face is a flat (#7344, the #7380 reviews):
//! its plane must bound the part over its length, and it holds only
//! over a run where its section is whole.
//!
//! Provenance: our own reading of a triangle mesh (plane clipping and
//! sections); no vendor material consulted.

use crate::geometry::{Point3, Triangle};

use super::super::axis::Axis;
use super::Cand;

fn lerp(p: Point3, q: Point3, s: f64) -> Point3 {
    Point3::new(p.x + (q.x - p.x) * s, p.y + (q.y - p.y) * s, p.z + (q.z - p.z) * s)
}

/// Whether any part of a facet over the axial range `[z0 + tol,
/// z1 - tol]` stands more than `tol / 4` outside the plane of `seed`:
/// then the plane does not bound the part there (a keyway's or a
/// pocket's floor, a face beside a step), and a ball on its offset line
/// would not ride it alone. Each facet is clipped to the range first,
/// so a facet that rises out of the plane only past the flat's axial
/// end does not count (mkinney's nit on the #7380 review).
pub(super) fn lifts(facets: &[Triangle], ax: &Axis, seed: &Cand, z0: f64, z1: f64, tol: f64) -> bool {
    let z = |p: Point3| ax.dir.dot(p - ax.origin);
    facets.iter().any(|t| {
        let mut poly = vec![t.a, t.b, t.c];
        for (sign, lim) in [(1.0, z0 + tol), (-1.0, z1 - tol)] {
            let f = |p: Point3| sign * (z(p) - lim);
            let mut out = Vec::with_capacity(poly.len() + 1);
            for (i, &p) in poly.iter().enumerate() {
                let q = poly[(i + 1) % poly.len()];
                if f(p) >= 0.0 {
                    out.push(p);
                }
                if (f(p) >= 0.0) != (f(q) >= 0.0) {
                    out.push(lerp(p, q, f(p) / (f(p) - f(q))));
                }
            }
            poly = out;
        }
        poly.iter().any(|&p| seed.n.dot(p - ax.origin) - seed.h > 0.25 * tol)
    })
}

/// The longest axial run `(t0, t1)` between the face's own vertex
/// stations over which its section spans `[lo, hi]` within `d`
/// (radians), with the run's narrowest section `(a, b)`. Between two
/// neighbouring stations the face's facets and their edges are fixed,
/// so each end of the section moves linearly: the section is read at
/// both ends of each gap from the facets that span the whole gap. A
/// gap no facet spans (a groove across the flat) breaks the run, and a
/// taper, a step or an angled end holds only where whole.
pub(super) fn steady(tris: &[&Triangle], ax: &Axis, rel: &dyn Fn(Point3) -> f64, (lo, hi): (f64, f64), d: f64) -> Option<(f64, f64, f64, f64)> {
    let z = |p: Point3| ax.dir.dot(p - ax.origin);
    let mut ts: Vec<f64> = tris.iter().flat_map(|t| [z(t.a), z(t.b), z(t.c)]).collect();
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // The section at `t` of the facets spanning the gap `[g0, g1]`.
    let section = |t: f64, g0: f64, g1: f64| {
        let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
        for tri in tris {
            let v = [tri.a, tri.b, tri.c];
            let zs = v.map(z);
            if zs.iter().any(|&x| x < g0 + 1e-9) && zs.iter().any(|&x| x > g1 - 1e-9) {
                for (p, q) in [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])] {
                    let (zp, zq) = (z(p), z(q));
                    if (zp - t) * (zq - t) > 0.0 {
                        continue;
                    }
                    let s = if (zq - zp).abs() > 1e-12 { (t - zp) / (zq - zp) } else { 0.0 };
                    for x in [lerp(p, q, s), q] {
                        if (z(x) - t).abs() <= 1e-9 {
                            a = a.min(rel(x));
                            b = b.max(rel(x));
                        }
                    }
                }
            }
        }
        (a <= lo + d && b >= hi - d).then_some((a, b))
    };
    let mut best: Option<(f64, f64, f64, f64)> = None;
    let mut run: Option<(f64, f64, f64)> = None;
    for g in ts.windows(2) {
        let (g0, g1) = (g[0], g[1]);
        let Some(((a0, b0), (a1, b1))) = section(g0, g0, g1).zip(section(g1, g0, g1)) else {
            run = None;
            continue;
        };
        let (a, b) = (a0.max(a1), b0.min(b1));
        let (t0, a, b) = run.map_or((g0, a, b), |(t0, ra, rb)| (t0, a.max(ra), b.min(rb)));
        run = Some((t0, a, b));
        if best.is_none_or(|s| g1 - t0 > s.1 - s.0) {
            best = Some((t0, g1, a, b));
        }
    }
    best
}
