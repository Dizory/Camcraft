//! #7573: Rotary Flow's radial stepdown plans its flow pattern once and
//! holds that one pattern outside each level's floor. The pins:
//! - the joined program is the program the per-level plan gave, move
//!   for move and note for note, on the stepdown fixtures: the oval
//!   tube (`stepdown`), the ring groove (`stepdown_groove`) and a hex
//!   bar. Each digest was taken on main before the change (96193c3b21);
//! - the ladder plans the pattern once per distinct planning frame: once
//!   on each fixture, however many levels it cuts (it planned `n + 1`
//!   times before: the finishing plan that sizes the ladder, then every
//!   level again).
//!
//! Gate map (#7573): covers camcraft_motion::multiaxis (rotary_flow,
//! rotary_flow_ladder, rotary_flow_plan) on this crate's own fixtures.
//!
//! Provenance: our own fixtures; nothing from vendor binaries.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_flow_ladder, rotary_flow_levels};

use crate::fixture::*;
use crate::stepdown::{blank, ladder, oval_pair, oval_tube, quiet, tool, LEAVE};
use crate::stepdown_groove::{grooved, BLANK_R as GROOVE_BLANK_R, R as GROOVE_R};

/// FNV-1a over the program's moves and notes, each float read through
/// its exact `Debug` spelling: any change of a bit of a move moves it.
fn digest(p: &Toolpath) -> u64 {
    let text = format!("{:?}|{:?}", p.moves, p.notes);
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// A hex bar: the open 6-sided prism of corner radius 10 (flats 8.66
/// off the axis) about world Z.
const HEX_R: f64 = 10.0;

/// A closed loop round the hex bar at axial station `v`: each side cut
/// into `per` equal steps, the corners on the model's corner lines.
fn hex_loop(v: f64, per: usize) -> Vec<Point3> {
    let corner = |k: usize| gp(HEX_R, TAU * (k % 6) as f64 / 6.0, v);
    let mut out = Vec::with_capacity(6 * per + 1);
    for k in 0..6 {
        let (a, b) = (corner(k), corner(k + 1));
        for i in 0..per {
            let t = i as f64 / per as f64;
            out.push(p3(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, v));
        }
    }
    out.push(out[0]);
    out
}

/// One stepdown case: chains, part, blank, ball diameter, stepover,
/// stock to leave.
struct Case {
    name: &'static str,
    chains: Vec<Vec<Point3>>,
    part: Vec<Triangle>,
    blank: Vec<Triangle>,
    ball_d: f64,
    stepover: f64,
    leave: f64,
}

fn cases() -> Vec<Case> {
    vec![
        Case { name: "oval", chains: oval_pair(), part: oval_tube(), blank: blank(), ball_d: tool().diameter, stepover: 1.0, leave: LEAVE },
        Case {
            name: "groove",
            chains: vec![ring(96, 10.0, -4.0), ring(96, 10.0, 4.0)],
            part: grooved(),
            blank: prism(96, GROOVE_BLANK_R, -8.0, 8.0),
            ball_d: 2.0 * GROOVE_R,
            stepover: 0.25,
            leave: 0.0,
        },
        Case {
            name: "hex bar",
            chains: vec![hex_loop(-3.0, 16), hex_loop(3.0, 16)],
            part: prism(6, HEX_R, -7.0, 7.0),
            blank: prism(96, 11.0, -8.0, 8.0),
            ball_d: 4.0,
            stepover: 1.0,
            leave: 0.2,
        },
    ]
}

/// Each fixture's program on main before #7573 (96193c3b21), planned
/// level by level: its move count, note count and digest.
const BEFORE: [(&str, usize, usize, u64); 3] = [
    ("oval", 3223, 8, 0xa936_2a58_a3ec_82cf),
    ("groove", 4859, 7, 0xb123_1c96_a737_61d0),
    ("hex bar", 2623, 6, 0x5a5c_66ad_5aa1_f746),
];

#[test]
fn the_stepdown_program_is_the_per_level_plan_move_for_move() {
    for (c, (name, moves, notes, want)) in cases().into_iter().zip(BEFORE) {
        assert_eq!(c.name, name);
        let t = ball(c.ball_d);
        let q = params(&t, Some(c.stepover));
        let path = rotary_flow_ladder(&c.chains, &c.part, Some(&c.blank), &stated_axis(), &q, &quiet(), c.leave, &ladder())
            .unwrap_or_else(|e| panic!("{name}: the ladder plans: {e:?}"));
        let got = (path.moves.len(), path.notes.len(), digest(&path));
        assert_eq!(got, (moves, notes, want), "{name}: the program moved off the per-level plan ({got:#x?}): {:?}", path.notes);
    }
}

#[test]
fn the_ladder_plans_its_pattern_once() {
    // One band, one frame: one pattern, against the levels + 1 plans
    // the per-level ladder made (the sizing plan, then every level).
    for (c, levels) in cases().into_iter().zip([5usize, 5, 3]) {
        let t = ball(c.ball_d);
        let q = params(&t, Some(c.stepover));
        let lv = rotary_flow_levels(&c.chains, &c.part, Some(&c.blank), &stated_axis(), &q, &quiet(), c.leave, &ladder())
            .unwrap_or_else(|e| panic!("{}: the levels plan: {e:?}", c.name));
        assert_eq!(lv.cut.len(), levels, "{}: {:?}", c.name, lv.notes);
        assert_eq!(lv.plans, 1, "{}: {} levels planned the pattern {} times", c.name, levels, lv.plans);
    }
}
