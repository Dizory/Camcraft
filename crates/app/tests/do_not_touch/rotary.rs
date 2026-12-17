//! #7407 (slice 1): "Do not touch" on Rotary Guided and Rotary Parallel,
//! through the operation layer, on the rotary suite's laid bar
//! (`common::rotary_bar`: wall r6 over x -16..-2, a shoulder cone to
//! x 2, the neck r5 to x 16). Before #7407 both kinds refused the
//! protected picks by name. Now:
//!
//! - the command takes them, and the project file keeps them;
//! - no ball centre of the program comes within the ball radius plus
//!   the clearance of a protected face, by the plain point-to-facet
//!   distance; the live post gate finds no problem;
//! - a pass that crosses a protected face stops before it and goes on
//!   after it, and the notes name the face;
//! - the axis and the guides still read the whole model.
//!
//! Provenance: our own fixtures over our own commands; no vendor
//! material.

use std::sync::Arc;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{GenerateOperation, History, SetOperationDoNotTouch};
use camcraft_app::geometry::{Point3, Triangle, feature::Features};
use camcraft_app::operation::{DoNotTouch, FeatureSel, GeoSel};
use camcraft_app::stock_sim::dist_seg_tri;
use camcraft_app::world::new_world;
use camcraft_app::{model, operation, project};
use flecs_ecs::prelude::World;

use crate::common::rotary_bar::{Kind, R, world_for};

const CLEAR: f64 = 0.5;

fn features(world: &World) -> Arc<Features> {
    let e = model::find_by_name(world, "bar").expect("bar");
    model::features_of(world, &e).expect("features")
}

/// Each face of the bar whose facets all pass `keep`, with its facets.
fn faces(world: &World, keep: impl Fn(&Triangle) -> bool) -> Vec<(GeoSel, Vec<Triangle>)> {
    let e = model::find_by_name(world, "bar").expect("bar");
    let tris = model::facets_of(world, &e).expect("facets");
    features(world)
        .faces
        .iter()
        .filter_map(|f| {
            let ts: Vec<Triangle> = f.facets.iter().map(|&i| tris[i as usize]).collect();
            (!ts.is_empty() && ts.iter().all(&keep))
                .then(|| (GeoSel { entity: "bar".into(), feature: FeatureSel::Face(f.id) }, ts))
        })
        .collect()
}

/// The neck's end cap at x 16.
fn end_cap(world: &World) -> Vec<(GeoSel, Vec<Triangle>)> {
    let cap = faces(world, |t| [t.a, t.b, t.c].iter().all(|p| (p.x - 16.0).abs() < 1e-6));
    assert_eq!(cap.len(), 1, "one end cap");
    cap
}

/// The shoulder cone's faces (x -2..2) on the +y side: a pass over them
/// cuts the wall before and the neck after.
fn shoulder(world: &World) -> Vec<(GeoSel, Vec<Triangle>)> {
    let s = faces(world, |t| [t.a, t.b, t.c].iter().all(|p| p.x >= -2.0 - 1e-6 && p.x <= 2.0 + 1e-6 && p.y > 1.0));
    assert!(!s.is_empty(), "the shoulder has faces on +y");
    s
}

fn protect(world: &World, picks: &[(GeoSel, Vec<Triangle>)]) {
    let dnt = DoNotTouch { clearance: CLEAR, picks: picks.iter().map(|(g, _)| g.clone()).collect() };
    let mut h = History::default();
    h.execute(world, SetOperationDoNotTouch::new(world, "OP", dnt).expect("the rotary kind takes 'Do not touch'"));
}

fn generate(world: &World) -> Toolpath {
    let e = model::find_by_name(world, "OP").expect("op");
    let op = model::operation_of(world, &e).expect("operation");
    let (path, warns) = operation::generate(world, &op, "OP").unwrap_or_else(|e| panic!("generates: {e}"));
    let blocking: Vec<_> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "verify is silent: {blocking:?}");
    path
}

/// Every ball centre along the program: each posed move's end, and ten
/// points on the straight chord from the centre before.
fn centres(path: &Toolpath) -> Vec<Point3> {
    let mut out = Vec::new();
    let mut prev: Option<Point3> = None;
    for m in &path.moves {
        let Some(a) = m.axis else { continue };
        let c = Point3::new(m.to.x + a[0] * R, m.to.y + a[1] * R, m.to.z + a[2] * R);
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

fn nearest(c: Point3, picks: &[(GeoSel, Vec<Triangle>)]) -> f64 {
    picks.iter().flat_map(|(_, ts)| ts).map(|t| dist_seg_tri(c, c, t)).fold(f64::INFINITY, f64::min)
}

/// The program keeps the clearance from `picks`; the plain one did not.
fn assert_clear(plain: &Toolpath, path: &Toolpath, picks: &[(GeoSel, Vec<Triangle>)]) {
    assert!(centres(plain).iter().any(|c| nearest(*c, picks) < R + CLEAR), "the plain program comes near the picks");
    for c in centres(path) {
        let d = nearest(c, picks);
        assert!(d >= R + CLEAR - 1e-6, "a ball centre at {c:?} stands {d:.4} mm from a protected face");
    }
    assert!(
        path.notes.iter().any(|n| n.contains("stop before 'Do not touch'") && n.contains("go on after it")),
        "the notes name the stops: {:?}",
        path.notes
    );
}

fn feeds(path: &Toolpath) -> usize {
    path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count()
}

#[test]
fn both_rotary_finishes_stop_short_of_a_protected_end_cap() {
    for kind in [Kind::Guided, Kind::Parallel] {
        let world = world_for(kind);
        let plain = generate(&world);
        let cap = end_cap(&world);
        protect(&world, &cap);
        let path = generate(&world);
        assert_clear(&plain, &path, &cap);
        assert!(feeds(&path) > 0, "{kind:?}: the rest of the bar is still cut");
        // The live post gate reads the cached program against the same items.
        let mut h = History::default();
        h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
        let problems = operation::avoid::live_avoid_problems(&world);
        assert!(problems.is_empty(), "{kind:?}: the post gate finds nothing: {problems:?}");
    }
}

#[test]
fn a_pass_over_a_protected_shoulder_stops_before_it_and_goes_on_after_it() {
    for kind in [Kind::Guided, Kind::Parallel] {
        let world = world_for(kind);
        let plain = generate(&world);
        let sh = shoulder(&world);
        protect(&world, &sh);
        let path = generate(&world);
        assert_clear(&plain, &path, &sh);
        // The cut on the +y side (within some 60 degrees of it) runs on
        // both sides of the shoulder.
        let cut: Vec<Point3> = path
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed)
            // A pass along the bar may be one long move: read both ends.
            .flat_map(|m| {
                m.axis.into_iter().flat_map(move |a| [m.from, m.to].map(|p| Point3::new(p.x + a[0] * R, p.y + a[1] * R, p.z + a[2] * R)))
            })
            .filter(|c| c.y > 0.5 * c.z.abs() + 2.0)
            .collect();
        assert!(cut.iter().any(|c| c.x < -6.0), "{kind:?}: the wall before the shoulder is cut");
        assert!(cut.iter().any(|c| c.x > 6.0), "{kind:?}: the neck after it is cut");
    }
}

#[test]
fn the_project_file_keeps_the_rotary_protected_picks() {
    let world = world_for(Kind::Guided);
    let dir = std::env::temp_dir().join(format!("camcraft-7407-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let plain_file = dir.join("plain.camproj");
    project::save(&world, &plain_file).expect("save");
    let text = std::fs::read_to_string(&plain_file).expect("read");
    assert!(!text.contains("do_not_touch"), "an empty list writes nothing");
    let cap = end_cap(&world);
    protect(&world, &cap);
    let file = dir.join("guarded.camproj");
    project::save(&world, &file).expect("save");
    let w = new_world();
    project::load(&w, &file).expect("a rotary op with 'Do not touch' loads");
    let e = model::find_by_name(&w, "OP").expect("op");
    let op = model::operation_of(&w, &e).expect("operation");
    assert_eq!(op.area.do_not_touch.picks, vec![cap[0].0.clone()]);
    assert_eq!(op.area.do_not_touch.clearance, CLEAR);
    let _ = std::fs::remove_dir_all(&dir);
}
