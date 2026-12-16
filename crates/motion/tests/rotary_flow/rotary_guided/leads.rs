//! The jump law of Rotary Guided read over the travel along the
//! cylinder (#7340): a step is steep when its radius change is more
//! than the ball radius and more than twice the pass's travel along
//! the cylinder - its axial travel and its turn about the axis at the
//! mean radius. A twisting pass over the flat of an oval travels
//! mostly around the part: its radius changes fast per millimetre of
//! axial travel but not per millimetre it travels. On the axial law
//! alone such a pass was refused as "a flight or a flute". A step that
//! is steep along the pass's own travel - a square end face under a
//! twisting guide - still stops the pass before it.
//!
//! Provenance: our own fixtures - an off-centre stadium bar (the
//! reporter's section: two half circles joined by flats) and a bar
//! with a spigot, built here from plane geometry.

use camcraft_motion::geometry::Triangle;

use super::parts::*;

/// The reporter's section about world Z: half circles of radius 20
/// about `(0, 7.26 +- 24)`, joined by flats at `x = +-20`, from
/// station 0 to `len`. The ray from the axis at azimuth `th` leaves
/// the section once (it is convex and holds the axis).
fn oval(len: f64) -> Vec<Triangle> {
    let (half, y0, c) = (20.0, 7.26, 24.0);
    let inside = |x: f64, y: f64| {
        let dy = (y - y0).clamp(-c, c);
        x.hypot(y - y0 - dy) <= half
    };
    let rim = move |_: f64, th: f64| {
        let (mut lo, mut hi) = (0.0, 100.0);
        for _ in 0..60 {
            let m = 0.5 * (lo + hi);
            if inside(m * th.cos(), m * th.sin()) {
                lo = m;
            } else {
                hi = m;
            }
        }
        lo
    };
    body(rim, 0.0, len, 2, 360)
}

#[test]
fn a_twisting_guide_over_the_flats_of_an_oval_plans_whole() {
    // The reporter's section and leads under a quarter-inch ball. On
    // the axial law the reporter's bar was refused at a pass over a
    // flat ("pass 13 jumps 5.123 mm in radius ... at axial station
    // 1.562 mm" at 100 mm); this short bar is refused at 150 mm, and at
    // 100 and 120 mm its passes stop mid-part as "a steep end face".
    // Over the flat the pass climbs 1.4 times its travel along the
    // cylinder, below the law's 2, but 3.9 times its axial travel.
    let facets = oval(20.0);
    let tool = ball(6.35);
    let r = 3.175;
    let mut p = params(&tool, Some(3.0));
    p.clearance = 80.0;
    p.retract = Some(68.0);
    let mut refused = Vec::new();
    for lead in [100.0, 120.0, 150.0] {
        let path = match plan(&[helix(60.0, lead, -2.0, 22.0)], &facets, &p) {
            Ok(path) => path,
            Err(e) => {
                refused.push(format!("the {lead} mm lead refuses the oval: {e}"));
                continue;
            }
        };
        let notes = path.notes.join("\n");
        // Whole: no pass stops short of the bar's ends (on the axial
        // law a 20 mm bar plans, but its passes stop mid-part).
        if notes.contains("stop") {
            refused.push(format!("the {lead} mm lead stops passes: {notes}"));
            continue;
        }
        assert!(!notes.contains("flight") && !notes.contains("flute"), "{notes}");
        let w = worst_climb(&path, r);
        assert!(w <= 1.0 + 1e-9, "a cut run of the {lead} mm lead climbs {w} times the law");
        no_swept_gouge(&path, &facets, r);
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

#[test]
fn a_square_end_face_under_a_twisting_guide_still_stops_every_pass_before_it() {
    // A bar of radius 10 to station 30, then a spigot of radius 4 to
    // station 40, under a 100 mm lead: along the pass's own travel the
    // 6 mm end face is still steep, and every pass stops before it.
    let mut facets = body(|_, _| 10.0, 0.0, 30.0, 8, 64);
    facets.extend(body(|_, _| 4.0, 30.0, 40.0, 8, 64));
    let tool = ball(4.0);
    let r = 2.0;
    let path = match plan(&[helix(12.0, 100.0, 0.0, 40.0)], &facets, &params(&tool, Some(1.5))) {
        Ok(path) => path,
        Err(e) => panic!("the square end refuses the twisted program: {e}"),
    };
    let notes = path.notes.join("\n");
    assert!(notes.contains("pass end(s) stop before a steep end face or wall"), "{notes}");
    for run in runs(&path, r) {
        for q in run {
            assert!(q.z <= 30.0 + r + 1e-6, "a cut centre stands on the spigot at {q:?}");
            assert!(cyl(q).1 > 10.0, "a cut centre stands below the bar's rim at {q:?}");
        }
    }
    let w = worst_climb(&path, r);
    assert!(w <= 1.0 + 1e-9, "a cut run climbs {w} times the law");
    no_swept_gouge(&path, &facets, r);
}
