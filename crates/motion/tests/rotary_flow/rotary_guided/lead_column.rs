//! #7985: the tool column over a Rotary Guided tangential lead, end to
//! end. The program is generated, then every posted feed and plunge is
//! swept with the real tool's flute (its axis from the ball centre up
//! the flute, at each sample along the move, under the move's own held
//! pose) against a thin flange of the part: a written lead may not
//! carry the flute through it.
//!
//! The middle of a chord: a slim ball on a wide lead takes long chords;
//! a flange band narrower than one chord, over the lead's top, stands
//! clear of each chord end's column but not of the stretch the flute
//! sweeps between them. Each lead the column cannot prove keeps its
//! plunge and the notes say so; the same part with no flange writes its
//! leads.
//!
//! The upper tool (the issue's other gap) is pinned at the lead planner
//! (`rotary_flow_emit`'s `column_tests`): Rotary Guided holds the tool
//! on the radial and keeps the lateral shift under the part's radius,
//! so its column already climbs to the hop here.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_guided,
//! rotary_lead, rotary_lead_column, rotary_flow_emit's lead) on this
//! suite's own parts.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{RotaryGuidedLinks, RotaryLead};
use camcraft_motion::tools::Tool;

use super::parts::*;

/// An open tube of radius `rho` from station `v0` to `v1` about world Z.
fn tube(rho: f64, v0: f64, v1: f64) -> Vec<Triangle> {
    let n = 256;
    (0..n)
        .flat_map(|j| {
            let (a, b) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
            let (p, q, r, s) = (gp(rho, a, v0), gp(rho, b, v0), gp(rho, b, v1), gp(rho, a, v1));
            [Triangle::new(p, q, r), Triangle::new(p, r, s)]
        })
        .collect()
}

/// The distance of `q` from the tube surface `(rho, v0, v1)` about Z.
fn off_tube(q: Point3, (rho, v0, v1): (f64, f64, f64)) -> f64 {
    let dr = (q.x * q.x + q.y * q.y).sqrt() - rho;
    let dv = if q.z < v0 { v0 - q.z } else if q.z > v1 { q.z - v1 } else { 0.0 };
    (dr * dr + dv * dv).sqrt()
}

/// The least clearance, less the flute radius, between the flute of
/// `tool` (from the ball centre up to its flute top) and the tube,
/// over every posted feed and plunge, sampled along each move under
/// its own pose. Below 0: the flute runs through the flange.
fn flute_clearance(path: &Toolpath, tool: &Tool, t: (f64, f64, f64)) -> f64 {
    let r = 0.5 * tool.diameter;
    let top = tool.flute_len - r;
    let mut worst = f64::INFINITY;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let Some(a) = m.axis else { continue };
        let up = p3(a[0], a[1], a[2]);
        for i in 0..=40 {
            let u = f64::from(i) / 40.0;
            let tip = at(m.from, m.to - m.from, u);
            let c = at(tip, up, r);
            for j in 0..=600 {
                let q = at(c, up, top * f64::from(j) / 600.0);
                worst = worst.min(off_tube(q, t) - r);
            }
        }
    }
    worst
}

/// `a + d * s`.
fn at(a: Point3, d: Point3, s: f64) -> Point3 {
    p3(a.x + d.x * s, a.y + d.y * s, a.z + d.z * s)
}

fn lead_count(path: &Toolpath, radius: f64) -> usize {
    let key = format!("tangential leads of {radius:.3} mm radius - ");
    path.notes
        .iter()
        .find_map(|n| n.split(&key).nth(1)?.split(' ').next()?.parse().ok())
        .unwrap_or_else(|| panic!("the lead count: {:?}", path.notes))
}

fn program(tool: &Tool, facets: &[Triangle], lead: RotaryLead, (clear, step): (f64, f64)) -> Toolpath {
    let mut p = params(tool, Some(step));
    (p.pass_lead, p.links, p.clearance, p.window) = (lead, RotaryGuidedLinks::OneWay, clear, Some((0.0, 40.0)));
    plan(&[curve(10.0, |_| 0.0, 0.0, 40.0, 40)], facets, &p).expect("the program plans")
}

/// The middle of a chord (#7985, gap b): a 0.5 mm ball on a 6 mm lead
/// takes 0.69 mm chords at the 0.01 mm budget. A flange band 0.1 mm
/// wide at R 23, centred under the lead's first chord (0.3 mm off each
/// end's column, more than the 0.25 mm flute radius) and 0.5 mm over
/// the lead's top, is missed by the end reads, not by the flute that
/// sweeps the chord.
#[test]
#[ignore = "known-fail #7985 | rotary_flow | rotary_guided::lead_column::a_flange_between_two_chord_ends_of_a_lead_keeps_the_plunge | the lead carries the flute"]
fn a_flange_between_two_chord_ends_of_a_lead_keeps_the_plunge() {
    let tool = ball(0.5);
    let radius: f64 = 6.0;
    let half = (1.0 - 0.01 / radius).acos();
    let mid = -radius * (2.0 * half).sin() * 0.5;
    let t = (23.0, mid - 0.05, mid + 0.05);
    let mut facets = cylinder();
    facets.extend(tube(t.0, t.1, t.2));
    let lead = RotaryLead::Tangential { radius };
    let knobs = (24.0, 0.45);
    let off = program(&tool, &facets, RotaryLead::None, knobs);
    let before = flute_clearance(&off, &tool, t);
    assert!(before > 0.0, "the lead-off program keeps the flute {before:.4} mm clear");
    let on = program(&tool, &facets, lead, knobs);
    let got = flute_clearance(&on, &tool, t);
    // known-fail-assert
    assert!(got > 0.0, "the lead carries the flute {:.4} mm into the flange: {:?}", -got, on.notes);
    assert_eq!(on.moves, off.moves, "no lead the column cannot prove is written");
    assert!(on.notes.iter().any(|n| n.contains("pass 1 keeps its plunge")), "{:?}", on.notes);
    let clean = program(&tool, &cylinder(), lead, knobs);
    assert!(lead_count(&clean, radius) > 0, "with no flange the leads are written: {:?}", clean.notes);
}

