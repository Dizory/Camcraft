//! #7026: a seeded property over corner angles, cutter radii and every
//! seam: the cut walk of an outside ring never comes inside the cutter
//! radius of the model. Provenance: analytic fixtures - a convex polygon
//! on a circle, grown by the cutter radius, its corners cut into chords
//! whose vertices lie on the true circle (as an offset tessellates them).

use std::f64::consts::PI;

use super::*;
use crate::machining2d::arcs::fit_arcs_sided;

/// The fit tolerance of a fine contour.
const TOL: f64 = 0.01;
/// How far a feed may come inside the cutter radius: rounding only.
const SINK: f64 = 1e-5;
/// A climb outside ring walks clockwise: the air is left of travel.
const AIR_LEFT: Option<bool> = Some(true);

/// A seeded generator (64-bit LCG, Knuth's MMIX constants): the same cases
/// on every host.
struct Lcg(u64);

impl Lcg {
    /// A number in `[0, 1)`.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A convex model, clockwise, with `k` vertices on a circle of radius 20
/// and every exterior turn at least 30 degrees (sharp corners down to an
/// inside angle of 15 degrees).
fn model(rng: &mut Lcg, k: usize) -> Vec<Point2> {
    let min = PI / 6.0;
    let w: Vec<f64> = (0..k).map(|_| rng.next() + 0.05).collect();
    let sum: f64 = w.iter().sum();
    let spare = 2.0 * PI - min * k as f64;
    let mut a = rng.next() * 2.0 * PI;
    let mut out = Vec::with_capacity(k);
    for wi in w {
        out.push(Point2::new(20.0 * a.cos(), 20.0 * a.sin()));
        a -= min + spare * wi / sum;
    }
    out
}

/// The cutter-centre ring of `m` at radius `r`, clockwise, without its
/// closing vertex: each corner is chords on the true circle, no chord
/// deeper than `sag`.
fn grown(m: &[Point2], r: f64, sag: f64) -> Vec<Point2> {
    let k = m.len();
    let step = 2.0 * (1.0 - sag / r).acos();
    let normal = |a: Point2, b: Point2| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        dx.atan2(-dy)
    };
    let mut out = Vec::new();
    for i in 0..k {
        let (prev, here, next) = (m[(i + k - 1) % k], m[i], m[(i + 1) % k]);
        let a_in = normal(prev, here);
        let turn = (a_in - normal(here, next)).rem_euclid(2.0 * PI);
        let chords = ((turn / step).ceil() as usize).max(2);
        out.extend((0..=chords).map(|c| {
            let a = a_in - turn * c as f64 / chords as f64;
            Point2::new(here.x + r * a.cos(), here.y + r * a.sin())
        }));
    }
    out
}

/// Distance from `p` to the segment `a`-`b`.
fn to_seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.x - a.x - dx * t).hypot(p.y - a.y - dy * t)
}

/// Distance from `p` (outside it) to the convex model `m`.
fn to_model(p: Point2, m: &[Point2]) -> f64 {
    (0..m.len()).map(|i| to_seg(p, m[i], m[(i + 1) % m.len()])).fold(f64::INFINITY, f64::min)
}

/// Points along `walk` from `start`: each line and arc sampled, its
/// midpoint included; an arc's radius goes from its start's to its end's.
fn samples(start: Point2, walk: &[Seg]) -> Vec<Point2> {
    const N: usize = 32;
    let mut out = vec![start];
    let mut cur = start;
    for seg in walk {
        match seg {
            Seg::Line(v) => {
                for &q in v {
                    out.extend((1..=N).map(|s| {
                        let t = s as f64 / N as f64;
                        Point2::new(cur.x + (q.x - cur.x) * t, cur.y + (q.y - cur.y) * t)
                    }));
                    cur = q;
                }
            }
            Seg::Arc { center, ccw, to } => {
                let (r0, r1) = (dist(cur, *center), dist(*to, *center));
                let a0 = (cur.y - center.y).atan2(cur.x - center.x);
                let sw = sweep(cur, *to, *center, *ccw);
                let sign = if *ccw { 1.0 } else { -1.0 };
                out.extend((1..=N).map(|s| {
                    let t = s as f64 / N as f64;
                    let (a, r) = (a0 + sign * sw * t, r0 + (r1 - r0) * t);
                    Point2::new(center.x + r * a.cos(), center.y + r * a.sin())
                }));
                cur = *to;
            }
        }
    }
    out
}

#[test]
fn no_seam_brings_the_cutter_inside_its_radius_at_any_corner() {
    let mut rng = Lcg(7026);
    let mut wrapped = 0;
    for case in 0..24 {
        let k = 3 + case % 4;
        let m = model(&mut rng, k);
        let r = 0.5 + 9.5 * rng.next();
        let sag = 0.001 + 0.008 * rng.next();
        let pts = grown(&m, r, sag);
        let n = pts.len();
        for s in 0..n {
            let poly: Vec<Point2> = (0..=n).map(|i| pts[(s + i) % n]).collect();
            let fit = fit_arcs_sided(&poly, TOL, AIR_LEFT);
            let walk = wrap_seam(&poly, fit.clone(), TOL, AIR_LEFT);
            if walk != fit {
                wrapped += 1;
            }
            for (i, q) in samples(poly[0], &walk).into_iter().enumerate() {
                let d = to_model(q, &m);
                assert!(
                    d >= r - SINK,
                    "case {case} (k {k}, r {r:.4}, sag {sag:.4}), seam {s}, sample {i} at ({:.4}, {:.4}): {:.6} mm inside",
                    q.x,
                    q.y,
                    r - d
                );
            }
        }
    }
    assert!(wrapped > 0, "no seam was wrapped: the property read nothing");
}
