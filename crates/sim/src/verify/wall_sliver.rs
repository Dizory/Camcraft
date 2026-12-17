//! Vertical curved-wall tessellation chord sliver detection (#7261).
//!
//! Provenance: our own surface-level classification over mesh edge topology.
//! A single-facet XY run check fails closed-loop invariance when a real
//! drafted or curved overhanging surface is finely subdivided into thin Z
//! strips (each strip can have a run under 0.02 mm while the surface as a
//! whole overhangs by millimeters). We therefore judge connected steep
//! surfaces, never isolated facets, and fail closed (keep the facet) whenever
//! a surface cannot be read unambiguously.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, VecDeque};

use crate::geometry::{Point3, Triangle};

const VERTICAL_COS_Z: f64 = 1e-6;
const STEEP_COS_Z: f64 = 0.15;
pub(crate) const SLIVER_MAX_RUN: f64 = 0.02;
const ALIGN_DOT: f64 = 0.7;
/// Minimum 3D normal cosine (~31.8 deg dihedral) for a steep facet to be
/// treated as smoothly continuing a flatter sloped facet (`cos_z < 0.65`),
/// excluding 45 deg chamfers (~0.71) and 90 deg caps.
const SMOOTH_SLOPE_DOT: f64 = 0.85;
const SMOOTH_SLOPE_MAX_COS_Z: f64 = 0.65;
const KEY_SCALE: f64 = 1e7; // 0.1 nm vertex matching
const KEY_MAX_COORD: f64 = 1e11;

type VKey = [i64; 3];

struct Steep {
    idx: usize,
    n3: [f64; 3],
    h: [f64; 2],
    u_up: [f64; 2],
    slope: f64,
    nz_sign: f64,
    z_lo: f64,
    z_hi: f64,
    width: f64,
    verts: Option<[VKey; 3]>,
}

struct Sloped {
    n3: [f64; 3],
    verts: Option<[VKey; 3]>,
}

#[derive(Clone, Copy)]
struct ActiveSlope(f64, f64); // (slope, z_hi)
impl PartialEq for ActiveSlope { fn eq(&self, o: &Self) -> bool { self.0.to_bits() == o.0.to_bits() } }
impl Eq for ActiveSlope {}
impl PartialOrd for ActiveSlope { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for ActiveSlope { fn cmp(&self, o: &Self) -> Ordering { self.0.total_cmp(&o.0) } }

fn vert_key(p: Point3) -> Option<VKey> {
    let q = |v: f64| (v.is_finite() && v.abs() <= KEY_MAX_COORD).then(|| (v * KEY_SCALE).round() as i64);
    Some([q(p.x)?, q(p.y)?, q(p.z)?])
}
fn dot2(a: [f64; 2], b: [f64; 2]) -> f64 { a[0] * b[0] + a[1] * b[1] }
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn tri_keys(t: &Triangle) -> Option<[VKey; 3]> { Some([vert_key(t.a)?, vert_key(t.b)?, vert_key(t.c)?]) }

/// For each facet in `facets`, returns `true` when the facet is strictly
/// vertical/degenerate or belongs to a readable steep surface (`cos_z < 0.15`)
/// whose total horizontal run is strictly under [`SLIVER_MAX_RUN`] (0.02 mm).
///
/// Fails closed: a steep facet (`1e-6 < cos_z < 0.15`) is marked `true` only
/// when its connected steep surface is readable, does not smoothly continue a
/// flatter sloped surface, and has horizontal run under 0.02 mm under both the
/// same-lean Z-envelope integral and the smooth-wall signed-slope profile.
#[must_use]
pub(crate) fn vertical_wall_sliver_mask(facets: &[Triangle]) -> Vec<bool> {
    let mut skip = vec![false; facets.len()];
    let mut steep: Vec<Steep> = Vec::new();
    let mut sloped: Vec<Sloped> = Vec::new();
    for (idx, t) in facets.iter().enumerate() {
        let (ux, uy, uz) = (t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z);
        let (vx, vy, vz) = (t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z);
        let (nx, ny, nz) = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx);
        let n_len = (nx * nx + ny * ny + nz * nz).sqrt();
        if !n_len.is_finite() || n_len == 0.0 {
            skip[idx] = true;
            continue;
        }
        let cos_z = nz.abs() / n_len;
        if cos_z <= VERTICAL_COS_Z {
            skip[idx] = true;
            continue;
        }
        let n3 = [nx / n_len, ny / n_len, nz / n_len];
        if cos_z >= STEEP_COS_Z {
            if cos_z < SMOOTH_SLOPE_MAX_COS_Z {
                sloped.push(Sloped { n3, verts: tri_keys(t) });
            }
            continue;
        }
        let n_xy = nx.hypot(ny);
        let z_lo = t.a.z.min(t.b.z).min(t.c.z);
        let z_hi = t.a.z.max(t.b.z).max(t.c.z);
        let dz = z_hi - z_lo;
        if !(n_xy.is_finite() && n_xy > 0.0 && dz.is_finite() && dz > 0.0) {
            continue; // fail closed: keep steep facet if metrics cannot be read
        }
        let h = [nx / n_xy, ny / n_xy];
        let nz_sign = if nz >= 0.0 { 1.0 } else { -1.0 };
        let u_up = [-nz_sign * h[0], -nz_sign * h[1]];
        let slope = nz.abs() / n_xy;
        let width = n_xy / dz;
        steep.push(Steep { idx, n3, h, u_up, slope, nz_sign, z_lo, z_hi, width, verts: tri_keys(t) });
    }
    if steep.is_empty() {
        return skip;
    }

    let (adj, unreadable) = build_steep_adjacency(&steep, &sloped);
    let keep_same_lean = mark_same_lean_overhangs(&steep, &adj, &unreadable);
    let keep_smooth = mark_smooth_wall_overhangs(&steep, &adj, &unreadable);

    for (k, s) in steep.iter().enumerate() {
        if !unreadable[k] && !keep_same_lean[k] && !keep_smooth[k] {
            skip[s.idx] = true;
        }
    }
    skip
}

fn build_steep_adjacency(steep: &[Steep], sloped: &[Sloped]) -> (Vec<Vec<usize>>, Vec<bool>) {
    let n = steep.len();
    let mut adj = vec![Vec::new(); n];
    let mut unreadable = vec![false; n];
    let mut edges: HashMap<(VKey, VKey), Vec<usize>> = HashMap::with_capacity(n * 2);

    for (k, s) in steep.iter().enumerate() {
        let Some(vk) = s.verts else {
            unreadable[k] = true;
            continue;
        };
        for j in 0..3 {
            let (a, b) = (vk[j], vk[(j + 1) % 3]);
            if a == b {
                unreadable[k] = true;
                continue;
            }
            let key = if a < b { (a, b) } else { (b, a) };
            edges.entry(key).or_default().push(k);
        }
    }

    for sl in sloped {
        let Some(vk) = sl.verts else { continue };
        for j in 0..3 {
            let (a, b) = (vk[j], vk[(j + 1) % 3]);
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(incident) = edges.get(&key) {
                for &k in incident {
                    if dot3(steep[k].n3, sl.n3).abs() > SMOOTH_SLOPE_DOT {
                        unreadable[k] = true;
                    }
                }
            }
        }
    }

    for incident in edges.values() {
        if incident.len() < 2 {
            continue;
        }
        for i in 0..incident.len() {
            let a = incident[i];
            for &b in &incident[i + 1..] {
                if a != b {
                    adj[a].push(b);
                    adj[b].push(a);
                }
            }
        }
        // Fail closed when 3+ smooth steep facets meet along one edge (coplanar Y-junction).
        if incident.len() > 2 {
            for &a in incident {
                let aligned = incident
                    .iter()
                    .filter(|&&b| b != a && dot2(steep[a].h, steep[b].h).abs() > ALIGN_DOT)
                    .count();
                if aligned >= 2 {
                    unreadable[a] = true;
                }
            }
        }
    }
    (adj, unreadable)
}

/// Check 1: edge-connected components of steep facets leaning in the same
/// horizontal direction (`u_up_a . u_up_b > ALIGN_DOT`). Computes the exact
/// Z-envelope integral `integral(max_slope(z) dz)`, which captures finely
/// subdivided overhangs (including narrow leaning tabs on vertical walls)
/// without depending on triangle count or horizontal curvature.
fn mark_same_lean_overhangs(steep: &[Steep], adj: &[Vec<usize>], unreadable: &[bool]) -> Vec<bool> {
    let n = steep.len();
    let mut visited = vec![false; n];
    let mut keep = vec![false; n];
    let mut queue = VecDeque::new();
    let mut comp = Vec::new();

    for start in 0..n {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        queue.push_back(start);
        comp.clear();
        let mut any_unreadable = unreadable[start];

        while let Some(a) = queue.pop_front() {
            comp.push(a);
            for &b in &adj[a] {
                if !visited[b] && dot2(steep[a].u_up, steep[b].u_up) > ALIGN_DOT {
                    visited[b] = true;
                    any_unreadable |= unreadable[b];
                    queue.push_back(b);
                }
            }
        }

        let run = if any_unreadable { f64::INFINITY } else { same_lean_run(steep, &comp) };
        if !run.is_finite() || run >= SLIVER_MAX_RUN {
            for &k in &comp {
                keep[k] = true;
            }
        }
    }
    keep
}

fn same_lean_run(steep: &[Steep], comp: &[usize]) -> f64 {
    if let &[only] = comp {
        let s = &steep[only];
        return s.slope * (s.z_hi - s.z_lo);
    }
    let mut starts: Vec<(f64, f64, f64)> = Vec::with_capacity(comp.len());
    let mut zs: Vec<f64> = Vec::with_capacity(comp.len() * 2);
    for &k in comp {
        let s = &steep[k];
        starts.push((s.z_lo, s.slope, s.z_hi));
        zs.push(s.z_lo);
        zs.push(s.z_hi);
    }
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    zs.sort_by(f64::total_cmp);
    zs.dedup();

    let mut heap: BinaryHeap<ActiveSlope> = BinaryHeap::new();
    let mut cursor = 0usize;
    let mut run = 0.0;
    for pair in zs.windows(2) {
        let (z0, z1) = (pair[0], pair[1]);
        while let Some(&(z_lo, slope, z_hi)) = starts.get(cursor) {
            if z_lo > z0 {
                break;
            }
            heap.push(ActiveSlope(slope, z_hi));
            cursor += 1;
        }
        while heap.peek().is_some_and(|top| top.1 <= z0) {
            heap.pop();
        }
        if let Some(top) = heap.peek() {
            run += top.0 * (z1 - z0);
        }
    }
    run
}

/// Check 2: edge-connected smooth steep surfaces (`|h_a . h_b| > ALIGN_DOT`)
/// with winding-independent consistent normal orientation propagated by BFS.
/// Integrates the width-weighted mean signed slope across Z and measures its
/// total excursion `max R(z) - min R(z)`. Alternating chord slivers on a true
/// vertical curved wall cancel to < 0.02 mm, while a staggered drafted cone
/// accumulates its full net overhang; non-orientable components fail closed.
fn mark_smooth_wall_overhangs(steep: &[Steep], adj: &[Vec<usize>], unreadable: &[bool]) -> Vec<bool> {
    let n = steep.len();
    let mut signs = vec![0.0f64; n];
    let mut keep = vec![false; n];
    let mut queue = VecDeque::new();
    let mut comp = Vec::new();

    for start in 0..n {
        if signs[start] != 0.0 {
            continue;
        }
        signs[start] = 1.0;
        queue.push_back(start);
        comp.clear();
        let mut fail_closed = unreadable[start];

        while let Some(a) = queue.pop_front() {
            comp.push(a);
            let ha = [signs[a] * steep[a].h[0], signs[a] * steep[a].h[1]];
            for &b in &adj[a] {
                let d = dot2(ha, steep[b].h);
                if d.abs() <= ALIGN_DOT {
                    continue;
                }
                let wanted = if d >= 0.0 { 1.0 } else { -1.0 };
                if signs[b] == 0.0 {
                    signs[b] = wanted;
                    fail_closed |= unreadable[b];
                    queue.push_back(b);
                } else if signs[b] != wanted {
                    fail_closed = true;
                }
            }
        }

        let run = if fail_closed { f64::INFINITY } else { smooth_wall_run(steep, &comp, &signs) };
        if !run.is_finite() || run >= SLIVER_MAX_RUN {
            for &k in &comp {
                keep[k] = true;
            }
        }
    }
    keep
}

fn smooth_wall_run(steep: &[Steep], comp: &[usize], signs: &[f64]) -> f64 {
    if let &[only] = comp {
        let s = &steep[only];
        return s.slope * (s.z_hi - s.z_lo);
    }
    let mut events: Vec<(f64, f64, f64)> = Vec::with_capacity(comp.len() * 2);
    let mut max_w = 0.0f64;
    let mut max_slope = 0.0f64;
    for &k in comp {
        let s = &steep[k];
        let signed_slope = -(signs[k] * s.nz_sign) * s.slope;
        let w = s.width;
        if !(w.is_finite() && w > 0.0 && signed_slope.is_finite()) {
            return f64::INFINITY;
        }
        max_w = max_w.max(w);
        max_slope = max_slope.max(s.slope);
        events.push((s.z_lo, w, w * signed_slope));
        events.push((s.z_hi, -w, -w * signed_slope));
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));

    let (mut cur_w, mut cur_ws) = (0.0f64, 0.0f64);
    let (mut r, mut r_min, mut r_max) = (0.0f64, 0.0f64, 0.0f64);
    let mut i = 0usize;
    let mut prev_z: Option<f64> = None;

    while let Some(&(z, _, _)) = events.get(i) {
        if let Some(z0) = prev_z
            && z > z0
            && cur_w > max_w * 1e-12
        {
            let mean_slope = (cur_ws / cur_w).clamp(-max_slope, max_slope);
            r += mean_slope * (z - z0);
            r_min = r_min.min(r);
            r_max = r_max.max(r);
        }
        while let Some(&(ez, dw, dws)) = events.get(i) {
            if ez != z {
                break;
            }
            cur_w += dw;
            cur_ws += dws;
            i += 1;
        }
        prev_z = Some(z);
    }
    r_max - r_min
}
