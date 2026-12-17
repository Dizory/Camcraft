//! The flat-face law's shape pins (#7344, the #7380 reviews): a face
//! that narrows along the axis, a face with something standing over
//! its plane, and the frozen chord near a flat's axial end.

use super::*;
use crate::multiaxis::rotary_flow_frame::{station_radial, tool_axis};
use crate::multiaxis::rotary_flow_unwrap::basis;

const PI: f64 = std::f64::consts::PI;
const R: f64 = 3.175;
const TOL: f64 = 0.01;
const N: usize = 240;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn ax() -> Axis {
    Axis { origin: Point3::ZERO, dir: p3(0.0, 0.0, 1.0) }
}

fn framed(facets: &[Triangle]) -> Basis {
    let mut b = basis(&ax()).unwrap();
    b.flats = FlatLaw::of(facets, &ax(), &b, R, TOL, &AxisControl::default());
    b
}

/// A circle of radius `rr` cut by the plane y = `h` (counter-clockwise).
fn d_section(rr: f64, h: f64) -> Vec<(f64, f64)> {
    (0..N)
        .map(|k| {
            let t = 2.0 * PI * k as f64 / N as f64;
            (rr * t.cos(), (rr * t.sin()).min(h))
        })
        .collect()
}

/// Consecutive rings (one vertex count, counter-clockwise) lofted into
/// outward walls; degenerate facets dropped.
fn loft(rings: &[(f64, Vec<(f64, f64)>)]) -> Vec<Triangle> {
    let mut f = Vec::new();
    for w in rings.windows(2) {
        let ((z0, s0), (z1, s1)) = (&w[0], &w[1]);
        for k in 0..s0.len() {
            let j = (k + 1) % s0.len();
            let (a0, b0, a1, b1) = (p3(s0[k].0, s0[k].1, *z0), p3(s0[j].0, s0[j].1, *z0), p3(s1[k].0, s1[k].1, *z1), p3(s1[j].0, s1[j].1, *z1));
            for t in [Triangle::new(a0, b0, b1), Triangle::new(a0, b1, a1)] {
                let n = (t.b - t.a).cross(t.c - t.a);
                if n.dot(n) > 1e-24 {
                    f.push(t);
                }
            }
        }
    }
    f
}

/// Every station of a ring at `z`, radius `rho`, reads the radial.
fn radial_ring(b: &Basis, z: f64, rho: f64) {
    for k in 0..3600 {
        let t = 2.0 * PI * k as f64 / 3600.0;
        let w = p3(rho * t.cos(), rho * t.sin(), z);
        assert_eq!(tool_axis(&ax(), b, w), station_radial(&ax(), b, w), "z {z}, azimuth {t}");
    }
}

#[test]
fn a_flat_holds_only_where_its_section_is_whole() {
    // A cone from R 20 (z 0) to R 14 (z 40), cut by the plane y = 15:
    // the flat narrows all along the axis. Its widest span held over
    // the whole length leaned a ball past its real edge 35.5 degrees.
    let cone: Vec<(f64, Vec<(f64, f64)>)> = (0..=80).map(|k| 0.5 * k as f64).map(|z| (z, d_section(20.0 - 0.15 * z, 15.0))).collect();
    let b = framed(&loft(&cone));
    // It holds only at its wide end, where it is within a cap of whole.
    let run = b.flats.as_ref().map(|l| (l.flats[0].z0, l.flats[0].z1));
    assert!(run.is_some_and(|(z0, z1)| z0 < 1.0 && z1 < 15.0), "the cone's run: {run:?}");
    // Wherever it holds, the held span lies on the face: at no station
    // of its run does the held edge stand past the section's edge.
    let y = 15.0 + R + TOL;
    for f in b.flats.iter().flat_map(|l| &l.flats) {
        for k in 0..=100 {
            let z = f.z0 + (f.z1 - f.z0) * k as f64 / 100.0;
            let edge = (20.0 - 0.15 * z).powi(2) - 225.0;
            for a in [f.lo, f.hi] {
                assert!((y * a.tan()).abs() <= edge.sqrt() + 1e-9, "held edge {a} past the face at z {z}");
            }
        }
    }
    // At z 22.8 the reviewer's ball (11.50, 16.11) reads the radial.
    radial_ring(&b, 22.8, 11.50f64.hypot(16.11));
    // A shaft stepped from R 20 to R 15 at z 20, cut by y = 14 over z 5 to 35.
    let (c20, c15) = (d_section(20.0, 99.0), d_section(15.0, 99.0));
    let (d20, d15) = (d_section(20.0, 14.0), d_section(15.0, 14.0));
    let rings = [(0.0, c20.clone()), (5.0, c20), (5.0, d20.clone()), (20.0, d20), (20.0, d15.clone()), (35.0, d15), (35.0, c15.clone()), (40.0, c15)];
    // It holds over its wide run (z 5 to 20) only; past the step every
    // station reads the radial.
    let b = framed(&loft(&rings));
    assert!(b.flats.is_some(), "the stepped flat's wide run did not freeze");
    for z in [20.0, 22.0, 28.0, 34.9] {
        radial_ring(&b, z, 14.0 + R + TOL);
    }
    let held = tool_axis(&ax(), &b, p3(5.0, 14.0 + R + TOL, 12.0)).unwrap();
    assert!(held[0].abs() < 1e-12 && (held[1] - 1.0).abs() < 1e-12, "over the wide run: {held:?}");
}

#[test]
fn a_ridge_a_tenth_proud_of_a_flat_unfreezes_it() {
    // A D flat y = 11 with a ridge 0.1 mm proud along its middle: every
    // facet of the ridge has a vertex 40 tol/4 outside the flat's plane
    // and one on it.
    let mut s: Vec<(f64, f64)> = d_section(15.0, 11.0);
    let at = s.iter().position(|p| p.1 >= 11.0 && p.0 < 1.0).unwrap();
    s.retain(|p| !(p.1 >= 11.0 && p.0.abs() < 1.0));
    s.splice(at..at, [(1.0, 11.0), (0.0, 11.1), (-1.0, 11.0)]);
    assert_eq!(framed(&loft(&[(0.0, s.clone()), (30.0, s)])).flats, None, "the flat under the ridge froze");
    // The same flat without the ridge freezes.
    let d = d_section(15.0, 11.0);
    assert!(framed(&loft(&[(0.0, d.clone()), (30.0, d)])).flats.is_some(), "the plain D flat did not freeze");
}

#[test]
fn a_chord_freezes_only_away_from_the_flats_axial_ends() {
    let d = d_section(15.0, 11.0);
    let b = framed(&loft(&[(0.0, d.clone()), (30.0, d)]));
    let law = b.flats.as_ref().expect("the D flat freezes");
    let y = 11.0 + R + TOL;
    for (z, frozen) in [(1.0, false), (29.0, false), (15.0, true)] {
        assert_eq!(law.frozen(&ax(), &b, p3(-3.0, y, z), p3(3.0, y, z)), frozen, "z {z}");
    }
}
