//! The lean's poses at a pass's ends (#7342). With a lead, the tool
//! takes the pass's first cut pose in the air and plunges under it, so
//! the first cut chord turns only by the station step: a lead of 10 or
//! 20 degrees generates where the whole lean, turned inside the first
//! feed move, was refused by the swept-ball guard. On a machine with one
//! rotary the lead turns the tool about the part axis only, and a lag
//! cannot be framed. A program with no lean is the same, bit for bit
//! (its digest is pinned from main).
//!
//! Provenance: our own fixtures; nothing of vendor binaries.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::multiaxis::{rotary_flow, AxisControl, RotaryLinkStyle};

use crate::fixture::*;
use crate::lobes::{oval_arcs, oval_strip};

fn lead(deg: f64) -> AxisControl {
    AxisControl { lead_deg: deg, lag_deg: 0.0, max_tilt_deg: Some(60.0) }
}

/// The angle between two poses, degrees.
fn turn(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos().to_degrees()
}

/// The largest turn of the pose over one feed move that touches the
/// part (not a plunge, a retract or a rapid).
fn max_cut_turn(path: &Toolpath) -> f64 {
    let mut worst = 0.0f64;
    for w in path.moves.windows(2) {
        if let (MoveKind::Feed, Some(a), Some(b)) = (w[1].kind, w[0].axis, w[1].axis) {
            if w[0].kind == MoveKind::Plunge || w[0].kind == MoveKind::Feed {
                worst = worst.max(turn(a, b));
            }
        }
    }
    worst
}

/// Every plunge arrives under a pose the tool already held on the
/// cylinder above: the move before it states the same pose.
fn plunges_turn_in_the_air(path: &Toolpath) {
    for (i, w) in path.moves.windows(2).enumerate() {
        if w[1].kind == MoveKind::Plunge {
            assert_eq!(w[0].axis, w[1].axis, "move {} plunges turning the axis", i + 1);
        }
    }
}

#[test]
fn a_lead_of_10_and_20_degrees_generates_on_the_oval() {
    let (facets, chains) = (oval_strip(), oval_arcs());
    let tool = ball(1.5);
    for deg in [10.0, 20.0, -10.0] {
        let q = params(&tool, Some(1.0));
        let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &lead(deg)).unwrap_or_else(|e| panic!("lead {deg}: {e}"));
        no_gouge(&path, &facets, 0.75);
        no_swept_gouge(&path, &facets, 0.75);
        plunges_turn_in_the_air(&path);
        let worst = max_cut_turn(&path);
        assert!(worst < deg.abs() * 0.5, "lead {deg}: a cut move turns {worst:.2} deg");
    }
    // The open pair's Spiral ramps across the band in the cut, and the
    // ramp's travel turns the lean with it: the guard is the real limit
    // there, and it refuses past the first pass, never at its first chord.
    let mut q = params(&tool, Some(1.0));
    q.link_style = RotaryLinkStyle::Spiral;
    if let Err(e) = rotary_flow(&chains, &facets, &stated_axis(), &q, &lead(10.0)) {
        assert!(!e.to_string().contains("move 3 "), "{e}");
    }
}

#[test]
fn a_lead_of_10_and_20_degrees_generates_on_a_round_prism() {
    let facets = prism(720, 20.0, 0.0, 20.0);
    // Two arcs round the prism on its own vertices, 120 degrees long.
    let ring = |z: f64| (0..=240).step_by(40).map(|k| gp(20.0, k as f64 * TAU / 720.0, z)).collect::<Vec<_>>();
    let chains = vec![ring(4.0), ring(8.0)];
    let tool = ball(3.175);
    for deg in [10.0, 20.0] {
        let mut q = params(&tool, Some(1.0));
        q.clearance = 30.0;
        let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &lead(deg))
            .unwrap_or_else(|e| panic!("lead {deg}: {e}"));
        no_swept_gouge(&path, &facets, 3.175 * 0.5);
        plunges_turn_in_the_air(&path);
        assert!(max_cut_turn(&path) < deg * 0.5, "lead {deg}");
    }
}

#[test]
fn a_one_rotary_lead_turns_about_the_axis_only_and_a_lag_is_refused() {
    let (facets, chains) = (oval_strip(), oval_arcs());
    let tool = ball(1.5);
    let mut q = params(&tool, Some(1.0));
    q.lean_about_axis = true;
    let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &lead(15.0)).expect("a 4-axis lead");
    no_swept_gouge(&path, &facets, 0.75);
    let mut leaned = 0;
    for (i, m) in path.moves.iter().enumerate() {
        let a = m.axis.expect("every move states a pose");
        // The stated axis is +Z: a turn about it keeps the pose square to Z.
        assert!(a[2].abs() < 1e-9, "move {i} tilts off the turn plane: {a:?}");
        let c = center_of(m, 0.75).expect("pose");
        let rho = (c.x * c.x + c.y * c.y).sqrt();
        let off = turn(a, [c.x / rho, c.y / rho, 0.0]);
        if m.kind == MoveKind::Feed && (off - 15.0).abs() < 1e-6 {
            leaned += 1;
        }
    }
    assert!(leaned > 20, "the cut moves lean 15 deg off the radial: {leaned}");
    let lag = AxisControl { lead_deg: 0.0, lag_deg: 5.0, max_tilt_deg: Some(60.0) };
    let e = rotary_flow(&chains, &facets, &stated_axis(), &q, &lag).expect_err("a 4-axis lag");
    assert!(e.to_string().contains("lean law cannot frame a pose"), "{e}");
}

/// FNV-1a over every move's Debug text (f64 prints round-trip exact):
/// kind, ends, feed, arc, pose.
fn digest(path: &Toolpath) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for m in &path.moves {
        for b in format!("{m:?}").bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

#[test]
fn a_program_with_no_lean_is_the_same_bit_for_bit() {
    // Digests read on main ffb3b69a85 (the kernel before #7342).
    let (facets, chains) = (oval_strip(), oval_arcs());
    let tool = ball(1.5);
    let mut got = Vec::new();
    for (style, shift) in [(RotaryLinkStyle::Lift, 0.0), (RotaryLinkStyle::Lift, 0.5), (RotaryLinkStyle::Spiral, 0.5)] {
        let mut q = params(&tool, Some(1.0));
        (q.link_style, q.lateral_shift) = (style, shift);
        let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()).expect("no lean");
        got.push(digest(&path));
    }
    assert_eq!(got, MAIN, "digests {got:x?}");
}

const MAIN: [u64; 3] = [1694869716605045928, 8506854082361305914, 16045465501257728410];
