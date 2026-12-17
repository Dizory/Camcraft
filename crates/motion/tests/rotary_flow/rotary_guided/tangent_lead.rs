//! #6762 part 2: the tangential lead-in and lead-out of Rotary Guided,
//! on the shared lead of #6770. On the plain cylinder (passes ride the
//! ball-centre radius 12) every pass a Lift hop joins enters along a
//! half circle that meets it moving along it, and leaves along the
//! mirrored one: no move lands on or leaves the finished surface along
//! the radial, and the tool holds one pose through each lead. A lead
//! that does not fit under the hop, or whose shank column meets a face
//! that overhangs it, is not written: the pass keeps its plunge or its
//! lift and the notes name it. A spiral end link that stays in the cut
//! takes no lead. The lead off is the program the kernel rode before
//! (the `one_way` digests pin it bit for bit).
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_guided,
//! rotary_guided_link, rotary_lead, rotary_lead_drive,
//! rotary_flow_emit's lead) on this suite's own parts.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{RotaryGuidedLinks, RotaryLead};

use super::parts::*;

/// The ball radius of the suite's 4 mm ball.
const R: f64 = 2.0;
/// The ball-centre radius the passes ride on the radius-10 cylinder.
const SKIN: f64 = 12.0;

/// The program on `facets` with `lead`, `links`, the clearance (the
/// hop) at `clear`, and the axial window `[0, 40]`, gouge-checked.
fn guided(facets: &[Triangle], guide: Vec<Point3>, lead: RotaryLead, links: RotaryGuidedLinks, clear: f64) -> Result<Toolpath, String> {
    let tool = ball(2.0 * R);
    let mut p = params(&tool, Some(3.0));
    (p.pass_lead, p.links, p.clearance, p.window) = (lead, links, clear, Some((0.0, 40.0)));
    let path = plan(&[guide], facets, &p).map_err(|e| e.to_string())?;
    no_gouge(&path, facets, R);
    no_swept_gouge(&path, facets, R);
    Ok(path)
}

fn straight() -> Vec<Point3> {
    curve(SKIN, |_| 0.0, 0.0, 40.0, 40)
}

fn centres(path: &Toolpath) -> Vec<Point3> {
    path.moves.iter().map(|m| center_of(m, R).expect("every move states its pose")).collect()
}

/// On the finished surface: the push-out keeps the ball radius plus the
/// chord margin, so the passes ride a hair over R 12.
fn on_skin(q: Point3) -> bool {
    cyl(q).1 < SKIN + 0.02
}

/// The radial part of the travel `a -> b`, read at the skin end `at`.
fn radial_part(a: Point3, b: Point3, at: Point3) -> f64 {
    let d = b - a;
    let l = d.dot(d).sqrt();
    let (th, _) = cyl(at);
    (d.x * th.cos() + d.y * th.sin()).abs() / l
}

/// Counts the leads of `on`: every plunge lands `2 * radius` off the
/// skin; every move that lands on the skin from off it, or leaves it,
/// runs along it (no radial plunge or lift on the finished surface);
/// each lead-in holds one pose from its plunge to the pass.
fn assert_tangent_leads(on: &Toolpath, radius: f64) -> usize {
    let c = centres(on);
    let mut leads = 0;
    for i in 1..c.len() {
        let (a, b) = (c[i - 1], c[i]);
        if on.moves[i].kind == MoveKind::Plunge {
            let rise = cyl(b).1 - SKIN;
            assert!((rise - 2.0 * radius).abs() < 0.05, "move {i}: a plunge lands {rise:.3} mm off the skin, not 2r");
            let join = (i..c.len()).find(|&j| on_skin(c[j])).expect("the lead reaches the pass");
            assert!(join - i >= 4, "move {i}: the lead is a chorded half circle");
            let pose = on.moves[i].axis;
            assert!((i..=join).all(|j| on.moves[j].axis == pose), "move {i}: the pose turns during the lead-in");
            leads += 1;
        }
        if on_skin(a) != on_skin(b) {
            let at = if on_skin(a) { a } else { b };
            let k = radial_part(a, b, at);
            assert!(k < 0.3, "move {i} meets the skin {k:.3} along the radial: {:?}", on.moves[i].kind);
        }
    }
    leads
}

#[test]
fn every_lift_join_takes_a_tangent_lead_and_no_plunge_or_lift_touches_the_skin() {
    for (links, guide) in [
        (RotaryGuidedLinks::OneWay, straight()),
        // A twisting guide, both ways: the circle lies in the twisted
        // travel's plane and the pose is still the join's.
        (RotaryGuidedLinks::BothWays, helix(SKIN, 80.0, 0.0, 40.0)),
    ] {
        let off = guided(&cylinder(), guide.clone(), RotaryLead::None, links, 16.0).unwrap();
        let on = guided(&cylinder(), guide, RotaryLead::Tangential { radius: 1.5 }, links, 16.0).unwrap();
        let passes = off.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
        assert!(passes >= 10, "{links:?}: a pass family, got {passes}");
        assert_eq!(assert_tangent_leads(&on, 1.5), passes, "{links:?}: every pass takes a lead-in");
        let want = format!("{passes} lead-ins and {passes} lead-outs written");
        assert!(on.notes.iter().any(|n| n.contains(&want)), "{links:?}: no note says {want:?}: {:?}", on.notes);
        assert!(!off.notes.iter().any(|n| n.contains("lead-")), "{links:?}: the lead off says nothing: {:?}", off.notes);
    }
}

#[test]
fn a_radius_that_does_not_fit_under_the_hop_keeps_every_plunge_and_lift_and_says_so() {
    let off = guided(&cylinder(), straight(), RotaryLead::None, RotaryGuidedLinks::BothWays, 16.0).unwrap();
    // A 2.5 mm half circle rises 5 mm off the skin at R 12, to R 17,
    // over the hop cylinder at R 16.
    let on = guided(&cylinder(), straight(), RotaryLead::Tangential { radius: 2.5 }, RotaryGuidedLinks::BothWays, 16.0).unwrap();
    assert_eq!(on.moves, off.moves, "every pass keeps today's plunge and lift");
    let n = off.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    for want in [
        "Rotary Guided: pass 1 keeps its plunge".to_string(),
        format!("pass {n} keeps its lift"),
        "does not fit under the hop".into(),
        "0 lead-ins and 0 lead-outs written".into(),
    ] {
        assert!(on.notes.iter().any(|n| n.contains(&want)), "no note says {want:?}: {:?}", on.notes);
    }
}

/// An open tube of radius `rho` from station `v0` to `v1` about world Z.
fn tube(rho: f64, v0: f64, v1: f64) -> Vec<Triangle> {
    let n = 64;
    (0..n)
        .flat_map(|j| {
            let (a, b) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
            let (p, q, r, s) = (gp(rho, a, v0), gp(rho, b, v0), gp(rho, b, v1), gp(rho, a, v1));
            [Triangle::new(p, q, r), Triangle::new(p, r, s)]
        })
        .collect()
}

#[test]
fn a_face_over_the_lead_that_only_the_shank_meets_keeps_the_plunge_and_names_the_pass() {
    // Two flanges at R 19, 2.2 to 3 mm past each end of the cut: the
    // 2 mm ball on a 1.5 mm lead (at most R 15, 1.5 mm past the end)
    // stays 4 mm clear of them, the radial plunge and lift at the end
    // stand 2.2 mm off them - but the shank over the lead's far side
    // runs through them.
    let mut facets = cylinder();
    facets.extend(tube(19.0, -3.0, -2.2));
    facets.extend(tube(19.0, 42.2, 43.0));
    let off = guided(&facets, straight(), RotaryLead::None, RotaryGuidedLinks::OneWay, 22.0).unwrap();
    let on = guided(&facets, straight(), RotaryLead::Tangential { radius: 1.5 }, RotaryGuidedLinks::OneWay, 22.0).unwrap();
    assert_eq!(on.moves, off.moves, "no lead under a flange is written");
    for want in ["pass 1 keeps its plunge", "the shank above it", "a face overhangs the lead", "0 lead-ins and 0 lead-outs written"] {
        assert!(on.notes.iter().any(|n| n.contains(want)), "no note says {want:?}: {:?}", on.notes);
    }
    // Without the flanges the same leads are written.
    let clear = guided(&cylinder(), straight(), RotaryLead::Tangential { radius: 1.5 }, RotaryGuidedLinks::OneWay, 22.0).unwrap();
    assert!(assert_tangent_leads(&clear, 1.5) >= 10, "{:?}", clear.notes);
}

#[test]
fn a_spiral_end_link_that_stays_in_the_cut_takes_no_lead() {
    let on = guided(&cylinder(), straight(), RotaryLead::Tangential { radius: 1.5 }, RotaryGuidedLinks::Spiral, 16.0).unwrap();
    let notes = on.notes.join("\n");
    let (ramps, ends) = notes
        .split("spiral links - ")
        .nth(1)
        .and_then(|t| {
            let mut w = t.split(' ');
            Some((w.next()?.parse::<usize>().ok()?, w.nth(1)?.parse::<usize>().ok()?))
        })
        .unwrap_or_else(|| panic!("the spiral note: {notes}"));
    assert_eq!(ramps, ends, "every end link stays in the cut on the cylinder: {notes}");
    // One lead-in onto the first pass, one lead-out off the last.
    assert_eq!(assert_tangent_leads(&on, 1.5), 1, "{notes}");
    assert!(notes.contains("1 lead-ins and 1 lead-outs written"), "{notes}");
}

#[test]
fn the_door_refuses_a_lead_radius_by_name() {
    for bad in [0.0, -2.0, f64::NAN, f64::INFINITY] {
        let e = guided(&cylinder(), straight(), RotaryLead::Tangential { radius: bad }, RotaryGuidedLinks::OneWay, 16.0).unwrap_err();
        assert!(e.contains("Rotary Guided") && e.contains("tangential lead radius"), "{bad}: {e}");
    }
}
