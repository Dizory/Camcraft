//! "Do not touch" on Rotary Guided (#7407, slice 1). A protected patch on
//! the plain cylinder stops each pass that would come within the
//! clearance of it. The pass goes on after the patch over a Lift link.
//! Every ball centre the program reaches keeps the ball radius plus the
//! clearance from the patch, by the plain point-to-facet distance and
//! never the kernel's own read. The full-tool swept check finds nothing.
//! The notes name the patch. An empty list, or an item that no pass
//! comes near, leaves the program as it was, move for move.
//!
//! Provenance: our own synthetic cylinder and patch; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::stock_sim::dist_seg_tri;
use camcraft_motion::verify::{AVOID_VERIFY_TOL, AvoidItem, AvoidSpec, Cutter};

use camcraft_motion::multiaxis::{AxisControl, rotary_guided_avoiding};

use super::parts::{TAU, ball, center_of, curve, cylinder, params, says, stated_axis};

const CLEAR: f64 = 0.5;

/// The cylinder's own facets over stations 16..24 and azimuths
/// 0..`sector` (radians): a patch on the surface the passes ride.
fn patch(sector: f64) -> Vec<Triangle> {
    cylinder()
        .into_iter()
        .filter(|t| {
            let g = Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0);
            let az = g.y.atan2(g.x).rem_euclid(TAU);
            g.z > 16.0 && g.z < 24.0 && g.x.hypot(g.y) > 9.0 && az < sector
        })
        .collect()
}

fn spec(items: Vec<(&str, Vec<Triangle>)>) -> AvoidSpec {
    AvoidSpec {
        items: items.into_iter().map(|(l, tris)| AvoidItem { label: l.into(), tris, edges: Vec::new() }).collect(),
        cutter: Cutter::of(&ball(6.0)),
        clearance: CLEAR,
    }
}

fn guide() -> Vec<Point3> {
    curve(10.0, |_| 0.0, 0.0, 40.0, 40)
}

fn run(avoid: Option<&AvoidSpec>) -> Toolpath {
    plan(avoid).expect("the program")
}

fn plan(avoid: Option<&AvoidSpec>) -> Result<Toolpath, camcraft_motion::machining2d::GenError> {
    let tool = ball(6.0);
    let p = params(&tool, Some(2.0));
    rotary_guided_avoiding(&[guide()], (&cylinder(), &stated_axis()), &p, (&AxisControl::default(), avoid))
}

/// Every ball centre along the program: each move's end, and ten
/// points on the straight chord from the centre before.
fn centres(path: &Toolpath) -> Vec<Point3> {
    let mut out = Vec::new();
    let mut prev: Option<Point3> = None;
    for m in &path.moves {
        let Some(c) = center_of(m, 3.0) else { continue };
        if let Some(p) = prev {
            for i in 1..10 {
                let t = f64::from(i) / 10.0;
                out.push(Point3::new(p.x + (c.x - p.x) * t, p.y + (c.y - p.y) * t, p.z + (c.z - p.z) * t));
            }
        }
        out.push(c);
        prev = Some(c);
    }
    out
}

fn nearest(c: Point3, tris: &[Triangle]) -> f64 {
    tris.iter().map(|t| dist_seg_tri(c, c, t)).fold(f64::INFINITY, f64::min)
}

#[test]
fn an_empty_list_or_an_item_no_pass_comes_near_leaves_the_program_as_it_was() {
    let plain = run(None);
    let empty = spec(Vec::new());
    let same = run(Some(&empty));
    assert_eq!(same.moves, plain.moves, "an empty list is no keep-out");
    assert_eq!(same.notes, plain.notes);
    let far = spec(vec![("far", vec![Triangle::new(Point3::new(0.0, 0.0, 500.0), Point3::new(1.0, 0.0, 500.0), Point3::new(0.0, 1.0, 500.0))])]);
    let kept = run(Some(&far));
    assert_eq!(kept.moves, plain.moves, "an item no pass comes near cuts nothing away");
    assert!(says(&kept, "no pass comes within the 0.500 mm clearance of 'Do not touch' far"), "{:?}", kept.notes);
}

#[test]
fn each_pass_stops_short_of_the_patch_and_goes_on_after_it() {
    let sector = TAU * 4.0 / 64.0;
    let tris = patch(sector);
    assert!(!tris.is_empty(), "the patch has facets");
    let plain = run(None);
    // The test means something: the plain program rides over the patch.
    assert!(centres(&plain).iter().any(|c| nearest(*c, &tris) < 3.0 + CLEAR), "the plain passes touch the patch");
    let sp = spec(vec![("patch", tris.clone())]);
    let path = run(Some(&sp));
    for c in centres(&path) {
        let d = nearest(c, &tris);
        assert!(d >= 3.0 + CLEAR, "a ball centre at {c:?} stands {d:.4} mm from the patch, inside 3 + {CLEAR}");
    }
    let hits = sp.hits_named(&path, AVOID_VERIFY_TOL).expect("the swept check runs");
    assert!(hits.is_empty(), "the full tool keeps the clearance: {hits:?}");
    // The passes over the patch's azimuths cut on both sides of it.
    let over = |c: &Point3| {
        let az = c.y.atan2(c.x).rem_euclid(TAU);
        az > 0.2 * sector && az < 0.8 * sector
    };
    let cut: Vec<Point3> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .filter_map(|m| center_of(m, 3.0))
        .filter(over)
        .collect();
    assert!(cut.iter().any(|c| c.z < 14.0), "the pass cuts before the patch");
    assert!(cut.iter().any(|c| c.z > 26.0), "and goes on after it");
    assert!(!cut.iter().any(|c| c.z > 17.0 && c.z < 23.0), "nothing is cut over the patch");
    assert!(says(&path, "stop before 'Do not touch' patch (clearance 0.500 mm) and go on after it"), "{:?}", path.notes);
    assert!(path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count() > plain.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count(), "each stop takes a Lift link");
}

#[test]
fn a_keep_out_over_the_whole_part_is_refused_by_name() {
    let all: Vec<Triangle> = cylinder();
    let sp = spec(vec![("everything", all)]);
    let why = match plan(Some(&sp)) {
        Ok(path) => panic!("planned {} moves inside the keep-out", path.moves.len()),
        Err(e) => e.to_string(),
    };
    assert!(why.contains("every pass comes within the 0.500 mm clearance of 'Do not touch' everything"), "{why}");
}
