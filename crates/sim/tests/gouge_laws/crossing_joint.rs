//! #7035: the crossing law (a) reads two chord ends a fraction of a
//! micron apart as one vertex where the walks through them only touch
//! there: the reach is a tenth of the gouge tolerance (1 um at the
//! 0.01 mm the operation layer verifies at). A zigzag 3D Pocket seated
//! the end of one ring and the start of the next 0.57 um apart; the
//! chord that left the later one crossed the first chord of the earlier
//! one 3 um (and 30 um) from that point, over floor both had cut, and
//! the post was held. A walk that passes through the other at the joint,
//! a joint past the reach, an end with no joined walk, a ray shorter
//! than two reaches and a crossing away from every end keep warning.
//!
//! Gate map (#7035): covers camcraft_sim::verify (crossing).
//!
//! Provenance: the orientation predicate (O'Rourke, "Computational
//! Geometry in C") the law already cites; our own fixtures (a reduced
//! path, no part data).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{VERTEX_SNAP_SHARE, crossed_pairs, crossed_pairs_all};

const Z: f64 = -21.25;
/// The gouge tolerance the pairs are read at (the operation layer's).
const TOL: f64 = 0.01;

type P = (f64, f64);

fn feed(a: P, za: f64, b: P, zb: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, za), Point3::new(b.0, b.1, zb), Some(1200.0))
}

fn flat(a: P, b: P) -> Move {
    feed(a, Z, b, Z)
}

fn add(p: P, d: P) -> P {
    (p.0 + d.0, p.1 + d.1)
}

/// Both readings of the law agree and give these pairs.
fn pairs(t: &Toolpath) -> Vec<[usize; 2]> {
    let all = crossed_pairs_all(t, TOL);
    assert_eq!(crossed_pairs(t, TOL), all, "bucketed == all-pairs");
    all
}

/// The exact-sign predicate, to show a fixture is on its knife edge.
fn exact(a0: P, a1: P, b0: P, b1: P) -> bool {
    let o = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let (oa, ob, oc, od) = (o(a0, a1, b0), o(a0, a1, b1), o(b0, b1, a0), o(b0, b1, a1));
    oa != 0.0 && ob != 0.0 && oc != 0.0 && od != 0.0 && (oa > 0.0) != (ob > 0.0) && (oc > 0.0) != (od > 0.0)
}

/// The reduced case at vertex `v`: ring A is entered by a ramp along it
/// that comes back to `v` (`ramp`: the last ramp chord descends onto the
/// plane, else it is flat) and cuts away from `v`; ring B arrives along
/// the same edge to `v + off` and leaves it by the chord to `v + off +
/// out`. Moves: 0 ramp back, 1 A's first cut, 2 B's arrival, 3 B's leave.
fn joint(v: P, off: P, out: P, ramp: bool, arrive: P) -> (Toolpath, [P; 4]) {
    joint_at(v, off, out, ramp, arrive, 1.0)
}

/// [`joint`] with every ray but the joint's offset `k` times as long.
fn joint_at(v: P, off: P, out: P, ramp: bool, arrive: P, k: f64) -> (Toolpath, [P; 4]) {
    let (out, arrive) = ((out.0 * k, out.1 * k), (arrive.0 * k, arrive.1 * k));
    let a1 = add(v, (0.279 * k, 0.0002 * k));
    let q = add(v, off);
    let (b0, b1) = (add(q, arrive), add(q, out));
    let moves = vec![feed(a1, if ramp { Z + 0.015 } else { Z }, v, Z), flat(v, a1), flat(b0, q), flat(q, b1)];
    (Toolpath { moves, ..Toolpath::default() }, [v, a1, q, b1])
}

/// The two leave chords of the case (2 mm up and 4.3 mm along).
const OUTS: [P; 2] = [(1.994, 0.34), (4.272, 0.084)];
/// B's arrival along the edge, 18 um long.
const ARRIVE: P = (-0.0182, 0.00066);
/// The case's joint: B's end 1 nm along and 0.573 um below A's start.
const OFF: P = (1e-6, -0.000573);
const ORIGINS: [P; 3] = [(0.0, 0.0), (-40.671829, -39.631244), (1000.0, -500.0)];

#[test]
fn the_reach_is_a_tenth_of_the_gouge_tolerance() {
    assert!((VERTEX_SNAP_SHARE * TOL - 1e-3).abs() < 1e-15, "1 um at 0.01 mm");
}

#[test]
fn a_ring_joint_under_a_micron_apart_that_only_touches_does_not_warn() {
    for v in ORIGINS {
        for out in OUTS {
            for ramp in [true, false] {
                let (t, [a0, a1, b0, b1]) = joint(v, OFF, out, ramp, ARRIVE);
                // The knife edge is real: the exact sign reads a crossing.
                assert!(exact(a0, a1, b0, b1), "{v:?} {out:?}: the fixture does not cross");
                assert_eq!(pairs(&t), Vec::<[usize; 2]>::new(), "{v:?} {out:?} ramp {ramp}");
            }
        }
    }
}

#[test]
fn a_walk_through_the_other_at_a_joint_under_a_micron_apart_still_warns() {
    // A runs straight through its vertex along +X; B comes up from below
    // to the same joint and leaves upward: it passes through A there.
    for v in ORIGINS {
        let q = add(v, OFF);
        let moves = vec![
            flat(add(v, (-1.0, 0.0)), v),
            flat(v, add(v, (1.0, 0.0))),
            flat(add(q, (0.0, -1.0)), q),
            flat(q, add(q, (0.3, 1.0))),
        ];
        let got = pairs(&Toolpath { moves, ..Toolpath::default() });
        assert!(got.contains(&[1, 3]), "{v:?}: the pass-through was hidden: {got:?}");
    }
}

#[test]
fn a_joint_one_to_two_microns_apart_keeps_the_exact_reading() {
    // The walks only touch, but the ends stand past the reach. The rays
    // are also 300 times as long (the shortest 5.5 mm), so no reach up to
    // 2.7 mm can stand the joint down by the short-ray rule instead.
    for v in ORIGINS {
        for dy in [-0.0011, -0.0015, -0.002] {
            for out in OUTS {
                for k in [1.0, 300.0] {
                    let (t, [a0, a1, b0, b1]) = joint_at(v, (1e-6, dy), out, true, ARRIVE, k);
                    assert!(exact(a0, a1, b0, b1), "{v:?} {dy} {out:?} x{k}: the fixture does not cross");
                    assert_eq!(pairs(&t), vec![[1, 3]], "{v:?} {dy} {out:?} x{k}");
                }
            }
        }
    }
}

#[test]
fn a_joint_with_no_walk_past_an_end_keeps_the_exact_reading() {
    // Only A's first cut and B's leave: no joined walk shows a touch.
    for v in ORIGINS {
        let (t, _) = joint(v, OFF, OUTS[0], true, ARRIVE);
        let lone = Toolpath { moves: t.moves[1..2].iter().chain(&t.moves[3..4]).cloned().collect(), ..Toolpath::default() };
        assert_eq!(pairs(&lone), vec![[0, 1]], "{v:?}");
    }
}

#[test]
fn a_ray_shorter_than_two_reaches_keeps_the_exact_reading() {
    // B arrives by a 1.5 um chord: its direction says nothing at a 1 um reach.
    for v in ORIGINS {
        let (t, _) = joint(v, OFF, OUTS[0], true, (-0.0015, 0.0));
        assert_eq!(pairs(&t), vec![[1, 3]], "{v:?}");
    }
}

#[test]
fn a_crossing_through_uncut_floor_away_from_every_end_still_warns() {
    // Two rows at cutting depth crossing mid-chord, each walk joined on
    // both sides: no end is near, the exact sign is the law.
    for v in ORIGINS {
        let moves = vec![
            flat(add(v, (-1.0, 0.0)), v),
            flat(v, add(v, (10.0, 0.0))),
            flat(add(v, (10.0, 0.0)), add(v, (11.0, 1.0))),
            flat(add(v, (4.0, -6.0)), add(v, (5.0, -5.0))),
            flat(add(v, (5.0, -5.0)), add(v, (5.0, 5.0))),
            flat(add(v, (5.0, 5.0)), add(v, (6.0, 6.0))),
        ];
        assert_eq!(pairs(&Toolpath { moves, ..Toolpath::default() }), vec![[1, 4]], "{v:?}");
    }
}
