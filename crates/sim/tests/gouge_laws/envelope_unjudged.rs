//! #7036: an envelope check that cannot judge a path says so by name.
//! Before the fix, a missing model, a missing finish tolerance or a refused
//! envelope scan read "move N cuts past the finish surface" at the first
//! cutting move - a gouge that nothing measured. The verdict must still
//! hold the post, and a measured gouge must still read as one.
//!
//! Provenance: our own fixtures; a ball whose tip stands `d` under a flat
//! face has its centre `r - d` from the face (elementary geometry).
//!
//! Gate map (#7036): covers camcraft_sim::verify (finish, warning, warning_text) and
//! camcraft_sim::stock_sim (scan, gouge).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{verify, EnvelopeUnjudgedWhy, Mode, ToolGeom, VerifyContext, Warning};

const R: f64 = 3.0;
const TOL: f64 = 0.05;
const HALF: f64 = 15.0;

/// A flat square plate of half side `HALF`, top at Z 0, `n` x `n` squares.
fn plate(n: usize) -> Vec<Triangle> {
    let s = 2.0 * HALF / n as f64;
    let p = |i: usize, j: usize| Point3::new(-HALF + s * i as f64, -HALF + s * j as f64, 0.0);
    let mut f = Vec::with_capacity(2 * n * n);
    for i in 0..n {
        for j in 0..n {
            f.push(Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)));
            f.push(Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1)));
        }
    }
    f
}

fn region() -> Region {
    let l = Loop::new(vec![
        Point2::new(-HALF, -HALF),
        Point2::new(HALF, -HALF),
        Point2::new(HALF, HALF),
        Point2::new(-HALF, HALF),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

/// The shape of a finish's start: a zero-length rapid, a rapid down, a
/// plunge to the face (move 2, the first cut), then `rows` feeds with the
/// ball tip `d` under the face.
fn finish_path(d: f64, rows: usize, len: f64) -> Toolpath {
    let start = Point3::new(-10.0, -10.0, 25.0);
    let mut moves = vec![
        Move::new(MoveKind::Rapid, start, start, None),
        Move::new(MoveKind::Rapid, start, Point3::new(-10.0, -10.0, 2.0), None),
        Move::new(MoveKind::Plunge, Point3::new(-10.0, -10.0, 2.0), Point3::new(-10.0, -10.0, -d), Some(300.0)),
    ];
    let mut x = -10.0;
    for _ in 0..rows {
        moves.push(Move::new(MoveKind::Feed, Point3::new(x, -10.0, -d), Point3::new(x + len, -10.0, -d), Some(1200.0)));
        x += len;
    }
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0 }
}

fn ball() -> ToolGeom {
    ToolGeom { radius: R, nose_radius: 0.0, flute_len: 15.0, shank_radius: R, shank_len: 40.0, holder_radius: 22.0, holder_len: 35.0 }
}

fn judge(path: &Toolpath, model: Option<&[Triangle]>, finish_tol: Option<f64>) -> Vec<Warning> {
    let wall = region();
    let tool = ball();
    let cx = VerifyContext {
        region: &wall,
        model,
        tool: &tool,
        mode: Mode::Envelope,
        stock_top_z: 0.0,
        clearance_z: 25.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol,
        ..Default::default()
    };
    verify(path, &cx)
}

/// The one unjudged verdict in `warns`, its text checked: it names the
/// first cut, holds the post, and never reads as a gouge.
fn unjudged(warns: &[Warning]) -> EnvelopeUnjudgedWhy {
    assert!(
        !warns.iter().any(|w| matches!(w, Warning::Gouge { .. } | Warning::Envelope { .. })),
        "nothing was measured, so nothing may read as a gouge: {warns:?}"
    );
    let found: Vec<_> = warns
        .iter()
        .filter_map(|w| match w {
            Warning::EnvelopeUnjudged { at, why } => Some((*at, *why, w)),
            _ => None,
        })
        .collect();
    let [(at, why, w)] = found[..] else {
        panic!("expected exactly one unjudged envelope: {warns:?}");
    };
    assert_eq!(at, 2, "reported at the first cutting move");
    assert!(w.blocks_post(), "an unjudged envelope holds the post");
    let text = w.to_string();
    assert!(text.starts_with("finish envelope NOT JUDGED from move 2: "), "{text}");
    assert!(!text.contains("cuts past"), "{text}");
    why
}

#[test]
fn no_model_reads_not_judged_not_a_gouge() {
    let warns = judge(&finish_path(0.0, 4, 2.0), None, Some(TOL));
    assert_eq!(unjudged(&warns), EnvelopeUnjudgedWhy::NoModel);
}

#[test]
fn no_tolerance_reads_not_judged_not_a_gouge() {
    let facets = plate(2);
    let warns = judge(&finish_path(0.0, 4, 2.0), Some(&facets), None);
    assert_eq!(unjudged(&warns), EnvelopeUnjudgedWhy::NoTolerance);
}

#[test]
fn a_refused_scan_reads_not_judged_not_a_gouge() {
    // A non-finite tolerance is one input the scan refuses.
    let facets = plate(2);
    let warns = judge(&finish_path(0.0, 4, 2.0), Some(&facets), Some(f64::INFINITY));
    assert_eq!(unjudged(&warns), EnvelopeUnjudgedWhy::ScanRefused);
    let text = Warning::EnvelopeUnjudged { at: 2, why: EnvelopeUnjudgedWhy::ScanRefused }.to_string();
    assert!(text.contains("envelope scan refused"), "{text}");
}

#[test]
fn a_judged_path_that_touches_reads_nothing() {
    let facets = plate(2);
    let warns = judge(&finish_path(0.0, 4, 2.0), Some(&facets), Some(TOL));
    assert!(
        !warns.iter().any(|w| matches!(w, Warning::Gouge { .. } | Warning::Envelope { .. } | Warning::EnvelopeUnjudged { .. })),
        "a ball riding the face is judged clean: {warns:?}"
    );
}

#[test]
fn a_measured_gouge_still_reads_as_a_gouge() {
    // Hostile: the ball sinks 0.3 mm into the face from the first cut on.
    let facets = plate(2);
    let warns = judge(&finish_path(0.3, 4, 2.0), Some(&facets), Some(TOL));
    let gouge = warns.iter().find_map(|w| match w {
        Warning::Envelope { gouge_mm, .. } => Some(*gouge_mm),
        _ => None,
    });
    assert!(gouge.is_some_and(|g| (g - 0.3).abs() < 1e-6), "the 0.3 mm gouge is measured: {warns:?}");
    assert!(!warns.iter().any(|w| matches!(w, Warning::EnvelopeUnjudged { .. })), "{warns:?}");
}

/// The trial's cause, reduced: a model so dense, under so many short
/// feeds, that the gouge scan of #7036 passed its 60M-pair budget and
/// refused. Since #7090 the walk bounds each bin and facet by a 3-D box,
/// so the plate is judged: clean, as a ball riding the face must be.
#[test]
#[ignore = "heavy lane: 720k facets under 4000 feeds; run with --release -- --ignored"]
fn a_dense_plate_under_many_feeds_is_judged() {
    let facets = plate(600);
    let started = std::time::Instant::now();
    let warns = judge(&finish_path(0.0, 4000, 0.005), Some(&facets), Some(TOL));
    eprintln!("720k-facet plate judged in {:.2} s", started.elapsed().as_secs_f64());
    assert!(
        !warns.iter().any(|w| matches!(w, Warning::Gouge { .. } | Warning::Envelope { .. } | Warning::EnvelopeUnjudged { .. })),
        "the dense plate is judged clean: {warns:?}"
    );
}
