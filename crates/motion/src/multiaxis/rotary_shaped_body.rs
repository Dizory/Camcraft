//! The flat-tool drop's law on one facet (#7523): the largest
//! `z - beta(q)` of one body of the cutter over one triangle, in the
//! tool's frame (tip at the origin, axis `z`). The law and why its
//! candidates suffice are set out in [`super::rotary_shaped_drop`].

use crate::geometry::Point3;

/// Golden-section steps on one edge: the interval shrinks to 0.618^64.
const GOLDEN_STEPS: usize = 64;

/// One body of revolution about the tool axis: radius `rho`, flat out
/// to `flat`, the corner arc of radius `corner` beyond, its bottom
/// lifted `b0` over the tip.
#[derive(Clone, Copy, Debug)]
pub(super) struct Body {
    pub(super) rho: f64,
    pub(super) flat: f64,
    pub(super) corner: f64,
    pub(super) b0: f64,
}

impl Body {
    pub(super) fn beta(&self, q: f64) -> f64 {
        if q <= self.flat {
            return self.b0;
        }
        let d = (q - self.flat).min(self.corner);
        self.b0 + self.corner - (self.corner * self.corner - d * d).max(0.0).sqrt()
    }
}

/// The largest `z - beta(q)` over the triangle `v` (tool frame) inside
/// the body's cylinder, None when no point of it lies inside. An edge
/// that cannot rise over `floor` is not searched.
pub(super) fn body_top(v: &[Point3; 3], b: &Body, floor: Option<f64>) -> Option<f64> {
    let f = |x: f64, y: f64, z: f64| {
        let q = (x * x + y * y).sqrt();
        (q <= b.rho).then(|| z - b.beta(q))
    };
    let take = |best: Option<f64>, c: Option<f64>| match (best, c) {
        (Some(a), Some(c)) => Some(a.max(c)),
        (a, c) => a.or(c),
    };
    let mut best = v.iter().fold(None, |m, p| take(m, f(p.x, p.y, p.z)));
    for k in 0..3 {
        best = take(best, edge_top(v[k], v[(k + 1) % 3], b, take(best, floor)));
    }
    take(best, face_top(v, b))
}

/// The largest `z - beta(q)` along the edge `p0..p1` inside the cylinder;
/// at most `over` when it cannot rise over it (its highest end less the
/// bottom at its nearest point to the tool axis).
fn edge_top(p0: Point3, p1: Point3, b: &Body, over: Option<f64>) -> Option<f64> {
    let (dx, dy) = (p1.x - p0.x, p1.y - p0.y);
    let dd = dx * dx + dy * dy;
    let ad = p0.x * dx + p0.y * dy;
    let aa = p0.x * p0.x + p0.y * p0.y - b.rho * b.rho;
    let (lo, hi) = if dd <= 1e-24 {
        if aa > 0.0 {
            return None;
        }
        (0.0, 1.0)
    } else {
        let disc = ad * ad - dd * aa;
        if disc < 0.0 {
            return None;
        }
        let r = disc.sqrt();
        (((-ad - r) / dd).max(0.0), ((-ad + r) / dd).min(1.0))
    };
    if lo > hi || lo.is_nan() || hi.is_nan() {
        return None;
    }
    let at = |s: f64| {
        let (x, y) = (p0.x + dx * s, p0.y + dy * s);
        p0.z + (p1.z - p0.z) * s - b.beta((x * x + y * y).sqrt().min(b.rho))
    };
    let ends = at(lo).max(at(hi));
    if b.corner <= 0.0 {
        return Some(ends);
    }
    if let Some(over) = over {
        let near = if dd <= 1e-24 { lo } else { (-ad / dd).clamp(lo, hi) };
        let (x, y) = (p0.x + dx * near, p0.y + dy * near);
        let high = (p0.z + (p1.z - p0.z) * lo).max(p0.z + (p1.z - p0.z) * hi);
        if high - b.beta((x * x + y * y).sqrt().min(b.rho)) <= over {
            return Some(ends);
        }
    }
    Some(ends.max(golden_max(at, lo, hi)))
}

/// The largest value of the concave `f` on `[lo, hi]`.
fn golden_max(f: impl Fn(f64) -> f64, lo: f64, hi: f64) -> f64 {
    golden(f, lo, hi).1
}

/// Where the concave `f` peaks on `[lo, hi]`, and its value there.
pub(super) fn golden(f: impl Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> (f64, f64) {
    let k = 0.5 * (5f64.sqrt() - 1.0);
    let (mut x1, mut x2) = (hi - k * (hi - lo), lo + k * (hi - lo));
    let (mut f1, mut f2) = (f(x1), f(x2));
    for _ in 0..GOLDEN_STEPS {
        if f1 < f2 {
            lo = x1;
            (x1, f1) = (x2, f2);
            x2 = lo + k * (hi - lo);
            f2 = f(x2);
        } else {
            hi = x2;
            (x2, f2) = (x1, f1);
            x1 = hi - k * (hi - lo);
            f1 = f(x1);
        }
    }
    if f1 >= f2 { (x1, f1) } else { (x2, f2) }
}

/// The face's own candidates: the corner's tangent point and the
/// plane's highest point on the cylinder wall, where they lie inside
/// the triangle (seen along the tool axis).
fn face_top(v: &[Point3; 3], b: &Body) -> Option<f64> {
    let (e1, e2) = (v[1] - v[0], v[2] - v[0]);
    let n = e1.cross(e2);
    let nl = n.dot(n).sqrt();
    if nl.is_nan() || nl <= 0.0 || n.z.abs() <= 1e-12 * nl {
        return None;
    }
    let (ga, gb) = (-n.x / n.z, -n.y / n.z);
    let plane = |x: f64, y: f64| v[0].z + ga * (x - v[0].x) + gb * (y - v[0].y);
    let g = (ga * ga + gb * gb).sqrt();
    let mut points = Vec::with_capacity(2);
    if g <= 1e-12 {
        points.push((0.0, 0.0));
    } else {
        let (ux, uy) = (ga / g, gb / g);
        let q = b.flat + b.corner * g / (1.0 + g * g).sqrt();
        points.push((q * ux, q * uy));
        points.push((b.rho * ux, b.rho * uy));
    }
    points
        .into_iter()
        .filter(|&(x, y)| inside(v, x, y))
        .map(|(x, y)| plane(x, y) - b.beta((x * x + y * y).sqrt().min(b.rho)))
        .fold(None, |m: Option<f64>, c| Some(m.map_or(c, |m| m.max(c))))
}

/// Is `(x, y)` inside the triangle `v` seen along `z` (its edges included)?
pub(super) fn inside(v: &[Point3; 3], x: f64, y: f64) -> bool {
    let side = |a: Point3, b: Point3| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
    let (s0, s1, s2) = (side(v[0], v[1]), side(v[1], v[2]), side(v[2], v[0]));
    (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0) || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0)
}
