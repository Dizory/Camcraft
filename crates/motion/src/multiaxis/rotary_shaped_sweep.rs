//! The flat-tool drop swept along a straight move at one pose (#7523):
//! the deepest one body of the cutter reaches into one triangle while its
//! tip slides from one point to another without turning.
//!
//! In the tool frame of the start (tip at the origin, axis `z`), the
//! cutter moved by `u d` holds a point `P` when `q(P - u d) <= R` and
//! `z(P) - u d_z >= beta(q(P - u d))`. The reach `z - u d_z - beta(q(P -
//! u d))` is concave in `(P, u)` jointly - linear less a convex rising
//! function of a norm of an affine map - on the convex set where the
//! triangle meets the moving cylinder, so its largest value over the
//! triangle is a concave function of `u` on an interval: the interval is
//! found from the convex distance of the triangle to the moving axis, and
//! the peak by a golden-section search over the drop's own law at each
//! `u` ([`super::rotary_shaped_body::body_top`]).

use crate::geometry::Point3;

use super::rotary_shaped_body::{body_top, golden, inside, Body};

/// Bisection steps for an end of the interval: it shrinks to 2^-60.
const HALVINGS: usize = 60;

/// Does the largest `z - beta(q)` of body `b` over the triangle `v`
/// (tool frame at the start) as the cutter moves by `u d`, `u` in
/// `[0, 1]`, rise over `allow`? Never when the triangle does not meet the
/// body's cylinder, nor when its highest point over the move less the
/// bottom at its nearest approach to the tool axis does not.
pub(super) fn swept_over(v: &[Point3; 3], d: Point3, b: &Body, allow: f64) -> bool {
    let at = |u: f64| v.map(|p| Point3::new(p.x - u * d.x, p.y - u * d.y, p.z - u * d.z));
    let gap = |u: f64| gap(&at(u));
    let (near, least) = golden(|u| -gap(u), 0.0, 1.0);
    let near = [(0.0, gap(0.0)), (1.0, gap(1.0)), (near, -least)].into_iter().fold((0.0, f64::INFINITY), |m, c| if c.1 < m.1 { c } else { m });
    if near.1 > b.rho {
        return false;
    }
    let high = v.iter().map(|p| p.z.max(p.z - d.z)).fold(f64::NEG_INFINITY, f64::max);
    if high - b.beta(near.1) <= allow {
        return false;
    }
    let meets = |u: f64| gap(u) <= b.rho;
    let end = |mut yes: f64, mut no: f64| {
        if meets(no) {
            return no;
        }
        for _ in 0..HALVINGS {
            let m = 0.5 * (yes + no);
            if meets(m) { yes = m } else { no = m }
        }
        yes
    };
    let (lo, hi) = (end(near.0, 0.0), end(near.0, 1.0));
    let reach = |u: f64| body_top(&at(u), b, None).unwrap_or(f64::NEG_INFINITY);
    if reach(lo).max(reach(hi)) > allow {
        return true;
    }
    hi > lo && golden(reach, lo, hi).1 > allow
}

/// The distance from the tool axis to the triangle `v` seen along `z`.
fn gap(v: &[Point3; 3]) -> f64 {
    if inside(v, 0.0, 0.0) {
        return 0.0;
    }
    (0..3)
        .map(|k| {
            let (a, b) = (v[k], v[(k + 1) % 3]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let dd = dx * dx + dy * dy;
            let s = if dd > 0.0 { (-(a.x * dx + a.y * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
            let (x, y) = (a.x + dx * s, a.y + dy * s);
            (x * x + y * y).sqrt()
        })
        .fold(f64::INFINITY, f64::min)
}
