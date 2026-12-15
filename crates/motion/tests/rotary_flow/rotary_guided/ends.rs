//! The steep end law of Rotary Guided (#7176): a pass that meets a
//! steep end face - a radius change of more than the ball radius
//! between neighbouring stations that the pass never comes back from -
//! stops at the last station before it. The steep span and all past it
//! are left uncut and named in the notes; the rest of the program is
//! planned. Read independently of the kernel: every emitted cut run
//! keeps the jump law (no two centres within half a ball radius along
//! the axis differ in radius by more than the ball radius), and the
//! swept ball clears the part. A flute crossing keeps its refusal
//! (`flutes`), and so does a pocket the pass comes back from
//! (`containment`).
//!
//! Provenance: our own fixtures - an oval bar cut off by a tilted
//! plane, and a bar with a spigot - built here from plane geometry.

use camcraft_motion::geometry::Triangle;

use super::parts::*;

/// An oval bar about world Z - semi-axes `a` along X and `b` along Y -
/// from station 0 (a square end) to the plane `z = l0 + t * x` (an
/// angled end). Both ends are capped by fans: the square end to the
/// axis at station 0, the angled end to `(0, 0, l0)` on its plane.
fn oval_bar(a: f64, b: f64, l0: f64, t: f64, nv: usize, nth: usize) -> Vec<Triangle> {
    let rim = |th: f64| a * b / ((b * th.cos()).hypot(a * th.sin()));
    let at = |i: usize, j: usize| {
        let th = TAU * (j % nth) as f64 / nth as f64;
        let r = rim(th);
        let top = l0 + t * r * th.cos();
        gp(r, th, top * i as f64 / nv as f64)
    };
    let mut out = Vec::with_capacity(2 * nv * nth + 2 * nth);
    for i in 0..nv {
        for j in 0..nth {
            let (p, q, r, s) = (at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
            out.push(Triangle::new(p, q, r));
            out.push(Triangle::new(p, r, s));
        }
    }
    let (c0, c1) = (p3(0.0, 0.0, 0.0), p3(0.0, 0.0, l0));
    for j in 0..nth {
        out.push(Triangle::new(c0, at(0, j + 1), at(0, j)));
        out.push(Triangle::new(c1, at(nv, j), at(nv, j + 1)));
    }
    out
}

/// The jump law over every emitted cut run, read from the posted
/// moves alone: the largest radius change between two centres of one
/// run within half a ball radius `r` along the axis.
fn worst_jump(path: &camcraft_motion::cl::Toolpath, r: f64) -> f64 {
    let mut worst = 0.0f64;
    for run in runs(path, r) {
        for (i, a) in run.iter().enumerate() {
            for b in &run[i + 1..] {
                if (b.z - a.z).abs() <= 0.5 * r {
                    worst = worst.max((cyl(*b).1 - cyl(*a).1).abs());
                }
            }
        }
    }
    worst
}

#[test]
fn an_oval_bar_with_an_angled_end_plans_and_names_the_steep_span_it_leaves() {
    // The reporter's part family: an oval bar (20 by 14 mm) whose end
    // is cut off by a plane tilted 27 degrees off square, under a
    // quarter-inch ball. On origin/main the first pass to meet the
    // face refused the whole program as "a flight or a flute".
    let facets = oval_bar(10.0, 7.0, 30.0, 0.5, 30, 96);
    let tool = ball(6.35);
    let r = 3.175;
    let path = match plan(&[helix(14.0, 400.0, 0.0, 30.0)], &facets, &params(&tool, None)) {
        Ok(path) => path,
        Err(e) => panic!("the angled end refuses the program: {e}"),
    };
    let notes = path.notes.join("\n");
    assert!(notes.contains("pass end(s) stop before a steep end face or wall"), "{notes}");
    assert!(notes.contains("the steep span and all past it are left uncut"), "{notes}");
    // Each stop is named by its pass, its station and its radius change.
    assert!(notes.contains(" mm (") && notes.contains(": pass "), "{notes}");
    assert!(!notes.contains("flight") && !notes.contains("flute"), "{notes}");
    let w = worst_jump(&path, r);
    assert!(w <= r + 1e-9, "a cut run changes {w} mm in radius within half a ball radius");
    no_swept_gouge(&path, &facets, r);
}

#[test]
fn a_square_end_face_inside_the_pass_span_stops_every_pass_before_it() {
    // A bar of radius 10 to station 30, then a spigot of radius 4 to
    // station 40: the square end face of the bar stands inside the
    // passes' span. On origin/main every pass refused at it.
    let mut facets = body(|_, _| 10.0, 0.0, 30.0, 8, 64);
    facets.extend(body(|_, _| 4.0, 30.0, 40.0, 8, 64));
    let tool = ball(4.0);
    let r = 2.0;
    let path = match plan(&[helix(12.0, 300.0, 0.0, 40.0)], &facets, &params(&tool, Some(1.5))) {
        Ok(path) => path,
        Err(e) => panic!("the square end refuses the program: {e}"),
    };
    let notes = path.notes.join("\n");
    assert!(notes.contains("pass end(s) stop before a steep end face or wall"), "{notes}");
    // No centre goes down the face: every cut centre stands on the bar,
    // at most one ball radius past its end, over its rim.
    for run in runs(&path, r) {
        for q in run {
            assert!(q.z <= 30.0 + r + 1e-6, "a cut centre stands on the spigot at {q:?}");
            assert!(cyl(q).1 > 10.0, "a cut centre stands below the bar's rim at {q:?}");
        }
    }
    let w = worst_jump(&path, r);
    assert!(w <= r + 1e-9, "a cut run changes {w} mm in radius within half a ball radius");
    no_swept_gouge(&path, &facets, r);
}

#[test]
fn an_end_that_thins_past_the_ball_stops_the_passes_that_reach_it() {
    // A 45-degree end: on part of the turn the face is shallow enough
    // to follow, down to where the ball would cross the rotation axis.
    // Those passes stop at the last station before, and the notes say
    // why; on origin/main the first axis crossing refused the program.
    let facets = oval_bar(10.0, 7.0, 30.0, 1.0, 30, 96);
    let tool = ball(6.35);
    let r = 3.175;
    let path = match plan(&[helix(14.0, 400.0, 0.0, 30.0)], &facets, &params(&tool, None)) {
        Ok(path) => path,
        Err(e) => panic!("the thinning end refuses the program: {e}"),
    };
    let notes = path.notes.join("\n");
    assert!(notes.contains("stop where the end of the part is thinner than the ball"), "{notes}");
    assert!(notes.contains("the ball would cross the rotation axis, and the end past them is left uncut"), "{notes}");
    for run in runs(&path, r) {
        for q in run {
            assert!(cyl(q).1 > r, "a cut centre stands within a ball radius of the axis at {q:?}");
        }
    }
    let w = worst_jump(&path, r);
    assert!(w <= r + 1e-9, "a cut run changes {w} mm in radius within half a ball radius");
    no_swept_gouge(&path, &facets, r);
}
