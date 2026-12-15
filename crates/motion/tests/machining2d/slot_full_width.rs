//! A Slot as wide as the tool. A Helix has no orbit on the centreline, so
//! it falls back to the axial dive and each dive is named (#5784). A Ramp
//! walks that centreline (#7114).
//! Provenance: our own entry law (#5784, #7114); no outside source.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d.

use super::machining2d::sp;
use camcraft_motion::cl::MoveKind;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::machining2d::{is_stand_in_dive, slot, SlotParams, STAND_IN_DIVE_NOTE};

#[test]
fn slot_full_width_admits_no_arm_and_says_so() {
    // sp() is the full-width channel: h = 0, a line. A helix has no area
    // to orbit in, so the law substitutes the axial dive it always posted
    // and names it (#5784). A ramp is a different law (#7114).
    let (a, b) = (Point2::new(0.0, 0.0), Point2::new(40.0, 0.0));
    let base = slot(a, b, &sp()).expect("valid");
    assert!(base.notes.is_empty(), "Plunge default says nothing: {:?}", base.notes);
    let t = slot(a, b, &SlotParams { entry: Entry3D::Helix, ..sp() }).expect("valid");
    assert!(
        t.notes[0].contains("no room the descent could stand in"),
        "refused without naming it: {:?}",
        t.notes
    );
    let dives = t.notes.iter().filter(|n| is_stand_in_dive(n)).count();
    assert!(dives >= 1, "each dive is named: {:?}", t.notes);
    assert!(
        t.notes.iter().any(|n| n == STAND_IN_DIVE_NOTE),
        "marked for the stand-in dive warning: {:?}",
        t.notes
    );
    assert_eq!(t.moves, base.moves, "Helix in a channelless slot must post the old dive");
}

/// #7114: a closed slot as wide as the tool still has a centreline. A Ramp
/// walks that line (one chord, or a zig-zag at the ramp angle). It does not
/// dive, and a shallower angle is the same ramp, not the same refusal.
#[test]
fn slot_full_width_ramp_walks_the_centreline() {
    let (a, b) = (Point2::new(-36.195, -2.54), Point2::new(-17.145, -2.54));
    let mut p = sp();
    p.tool_diameter = 6.35;
    p.width = 6.35;
    p.top_z = 0.0;
    p.bottom_z = -2.54;
    p.stepdown = 1.27;
    p.entry = Entry3D::Ramp;
    assert_centreline_ramp("default angle", a, b, &p);
    p.links.approach.ramp_angle = 1.0;
    assert_centreline_ramp("1 deg", a, b, &p);
}

fn assert_centreline_ramp(case: &str, a: Point2, b: Point2, p: &SlotParams) {
    let t = slot(a, b, p).unwrap_or_else(|e| panic!("{case}: {e}"));
    assert!(
        t.notes.iter().all(|n| !n.contains("no room") && !is_stand_in_dive(n) && n != STAND_IN_DIVE_NOTE),
        "{case}: a full-width ramp stays a ramp: {:?}",
        t.notes
    );
    let ramp = t.moves.iter().any(|m| {
        m.kind == MoveKind::Feed
            && (m.from.z - m.to.z).abs() > 1e-9
            && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6
    });
    assert!(ramp, "{case}: the entry must descend along the centreline, not straight down");
    assert!(
        t.moves.iter().all(|m| m.kind != MoveKind::Plunge),
        "{case}: no axial plunge: {:?}",
        t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).collect::<Vec<_>>()
    );
    let (x0, x1) = (a.x.min(b.x) - 1e-6, a.x.max(b.x) + 1e-6);
    for m in &t.moves {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        for q in [m.from, m.to] {
            let inside = (q.y - a.y).abs() <= 1e-6 && q.x >= x0 && q.x <= x1;
            assert!(inside, "{case}: a cutting move left the centreline: {q:?}");
        }
    }
}
