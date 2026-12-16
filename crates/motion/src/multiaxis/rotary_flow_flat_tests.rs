//! The flat-face pose law's own pins (#7344): which faces freeze, the
//! law's continuity, and the stock a frozen chord leaves on its flat -
//! read off the emitter's own tips and poses, without the guard.

use super::*;
use crate::cl::MoveKind;
use crate::multiaxis::rotary_flow_emit::Emitter;
use crate::multiaxis::rotary_flow_frame::{station_radial, tool_axis};
use crate::multiaxis::rotary_flow_unwrap::basis;

const R_END: f64 = 19.0;
const C: f64 = 12.2;
const Y0: f64 = 0.3;
const R: f64 = 3.175;
const TOL: f64 = 0.01;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn ax() -> Axis {
    Axis { origin: Point3::ZERO, dir: p3(0.0, 0.0, 1.0) }
}

/// A closed section about world Z, walled from z 0 to 30.
fn wall(s: &[(f64, f64)]) -> Vec<Triangle> {
    let mut t = Vec::new();
    for k in 0..s.len() {
        let (a, b) = (s[k], s[(k + 1) % s.len()]);
        t.push(Triangle::new(p3(a.0, a.1, 0.0), p3(b.0, b.1, 0.0), p3(b.0, b.1, 30.0)));
        t.push(Triangle::new(p3(a.0, a.1, 0.0), p3(b.0, b.1, 30.0), p3(a.0, a.1, 30.0)));
    }
    t
}

/// The #7169 oval's shape: two half-cylinders of radius 19 on centres
/// +-12.2 on X, joined by the flats y = 0.3 +- 19.
fn stadium() -> Vec<Triangle> {
    let pi = std::f64::consts::PI;
    let arc = |cx: f64, t0: f64, k: usize| {
        let t = t0 + pi * k as f64 / 48.0;
        (cx + R_END * t.cos(), Y0 + R_END * t.sin())
    };
    let mut s: Vec<(f64, f64)> = (0..=48).map(|k| arc(C, -0.5 * pi, k)).collect();
    s.extend((0..=48).map(|k| arc(-C, 0.5 * pi, k)));
    wall(&s)
}

fn polygon(n: usize, rad: f64) -> Vec<Triangle> {
    let s: Vec<(f64, f64)> = (0..n)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / n as f64;
            (rad * t.cos(), rad * t.sin())
        })
        .collect();
    wall(&s)
}

fn law_of(facets: &[Triangle]) -> Option<FlatLaw> {
    let b = basis(&ax()).unwrap();
    FlatLaw::of(facets, &ax(), &b, R, TOL, &AxisControl::default())
}

fn framed(facets: &[Triangle]) -> Basis {
    let mut b = basis(&ax()).unwrap();
    b.flats = FlatLaw::of(facets, &ax(), &b, R, TOL, &AxisControl::default());
    b
}

#[test]
fn the_stadium_freezes_its_two_flats_on_their_own_normals() {
    let law = law_of(&stadium()).expect("the stadium has flats");
    assert_eq!(law.flats.len(), 2, "{law:?}");
    let b = framed(&stadium());
    for (y, n) in [(Y0 + R_END + R + TOL, 1.0), (Y0 - R_END - R - TOL, -1.0)] {
        for x in [-C, -3.0, 0.0, 7.5, C] {
            let p = tool_axis(&ax(), &b, p3(x, y, 12.0)).unwrap();
            assert_eq!(p, law.pose(&ax(), &b, p3(-C, y, 3.0)).unwrap(), "x {x}");
            assert!(p[0].abs() < 1e-12 && p[2].abs() < 1e-12 && (p[1] - n).abs() < 1e-12, "{p:?}");
        }
    }
}

#[test]
fn the_law_is_the_radial_bit_for_bit_off_the_zones_and_continuous_through_them() {
    let b = framed(&stadium());
    // Off every zone: the station radial itself.
    for w in [p3(31.0, 0.3, 5.0), p3(-31.0, -0.2, 5.0)] {
        assert_eq!(tool_axis(&ax(), &b, w), station_radial(&ax(), &b, w));
    }
    // Round the whole turn in 0.01 degree steps, the pose never jumps
    // and never turns back against the azimuth.
    let n = 36_000;
    let at = |k: usize| {
        let t = std::f64::consts::TAU * k as f64 / n as f64;
        tool_axis(&ax(), &b, p3(25.0 * t.cos(), 25.0 * t.sin(), 1.0)).unwrap()
    };
    let mut prev = at(0);
    for k in 1..=n {
        let p = at(k);
        let turn = (prev[0] * p[1] - prev[1] * p[0]).atan2(prev[0] * p[0] + prev[1] * p[1]);
        assert!((-1e-12..=2.0 * std::f64::consts::TAU / n as f64 + 1e-9).contains(&turn), "step {k}: {turn}");
        prev = p;
    }
}

#[test]
fn round_and_cornered_bars_freeze_nothing() {
    // A 72-gon's faces each turn the radial 5 degrees - under the cap.
    assert_eq!(law_of(&polygon(72, 10.0)), None);
    // A coarse 12-gon's faces pass the cap, but their zones meet.
    assert_eq!(law_of(&polygon(12, 10.0)), None);
    // A square bar: every flat's zone meets its neighbours' (a corner
    // law is a later slice).
    assert_eq!(law_of(&polygon(4, 20.0)), None);
}

#[test]
fn a_lean_or_a_lateral_shift_keeps_the_radial_law() {
    let mut b = basis(&ax()).unwrap();
    let lean = AxisControl { lead_deg: 5.0, ..AxisControl::default() };
    assert_eq!(FlatLaw::of(&stadium(), &ax(), &b, R, TOL, &lean), None);
    b.shift = 1.0;
    assert_eq!(FlatLaw::of(&stadium(), &ax(), &b, R, TOL, &AxisControl::default()), None);
}

#[test]
fn a_frozen_chord_leaves_no_stock_on_its_flat() {
    // One chord across the whole top flat, its ends on the flat's own
    // offset line, emitted with the round ends' blend stations around
    // it. The stock is read off the emitted tips and poses alone: the
    // ball centre at each fraction is the straight tip plus `r` along
    // the normalized pose blend, its height over the plane y = Y0 + 19.
    let b = framed(&stadium());
    let c = AxisControl::default();
    let h = Y0 + R_END + R + TOL;
    let round = |t: f64| p3(C + (R_END + R + TOL) * t.cos(), Y0 + (R_END + R + TOL) * t.sin(), 12.0);
    let mut centres: Vec<Point3> = (0..=40).map(|k| round(0.5 * std::f64::consts::PI * k as f64 / 40.0)).collect();
    centres.push(p3(-C, h, 12.0));
    let a = ax();
    let mut e = Emitter::new(&a, &b, &c, R, 40.0, 500.0, 100.0);
    e.open(centres[0]).unwrap();
    e.pass(&centres).unwrap();
    let path = e.finish(Vec::new()).unwrap();
    let mut prev: Option<[f64; 3]> = None;
    let mut worst = f64::NEG_INFINITY;
    let mut flat_moves = 0;
    let mut held = true;
    for m in &path.moves {
        let a1 = m.axis.unwrap();
        let a0 = prev.unwrap_or(a1);
        prev = Some(a1);
        if m.kind != MoveKind::Feed {
            continue;
        }
        for k in 0..=200 {
            let u = k as f64 / 200.0;
            let l = [0, 1, 2].map(|i| a0[i] + (a1[i] - a0[i]) * u);
            let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
            let cx = m.from.x + (m.to.x - m.from.x) * u + R * l[0] / n;
            let cy = m.from.y + (m.to.y - m.from.y) * u + R * l[1] / n;
            if cx.abs() <= C {
                worst = worst.max(cy - (Y0 + R_END) - R);
            }
        }
        if (m.to.y + R * a1[1] - h).abs() < 1e-9 && (m.from.y + R * a0[1] - h).abs() < 1e-9 {
            flat_moves += 1;
            held &= a0 == a1;
        }
    }
    assert!(worst <= TOL + 1e-9, "the ball rides {worst:.4} mm over the flat, past {TOL} mm");
    assert!(worst >= -1e-9, "the ball dips {worst:.6} mm into the flat");
    assert_eq!(flat_moves, 1, "one chord crosses the flat");
    assert!(held, "the flat chord turns the pose");
}
