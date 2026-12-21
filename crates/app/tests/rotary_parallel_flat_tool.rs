//! #7523 slice 1: Rotary Parallel takes a flat end mill and a bull nose.
//! On a turned bar (R 10, a taper to R 8, R 8) the program the app
//! generates is judged by the verifier on the REAL cutter (the posed
//! sweep of #7520): no gouge, no "not judged", and the rest - not
//! measured yet for a flat tool - holds the post by name. The options
//! the slice does not prove refuse by name through the app.
//!
//! Provenance: our own fixture (a turned bar with a taper).
//! Gate map (#7523): covers app::operation, sim::verify, motion::multiaxis.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CommandError, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const N: usize = 96;

/// The bar's closed surface of revolution about x: R 10 over 0..12, a
/// taper to R 8 over 12..18, R 8 over 18..28, both ends capped.
fn turned_bar() -> Vec<Triangle> {
    let ring = |r: f64, x: f64, k: usize| {
        let a = std::f64::consts::TAU * (k % N) as f64 / N as f64;
        Point3::new(x, r * a.cos(), r * a.sin())
    };
    let mut t = Vec::new();
    for (x0, r0, x1, r1) in [(0.0, 10.0, 12.0, 10.0), (12.0, 10.0, 18.0, 8.0), (18.0, 8.0, 28.0, 8.0)] {
        for k in 0..N {
            let (a, b, c, d) = (ring(r0, x0, k), ring(r0, x0, k + 1), ring(r1, x1, k + 1), ring(r1, x1, k));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
        }
    }
    for k in 0..N {
        t.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), ring(10.0, 0.0, k + 1), ring(10.0, 0.0, k)));
        t.push(Triangle::new(Point3::new(28.0, 0.0, 0.0), ring(8.0, 28.0, k), ring(8.0, 28.0, k + 1)));
    }
    t
}

fn params(stock_to_leave: f64, lead_deg: f64) -> OpParams {
    OpParams::RotaryParallel {
        tolerance: 0.2,
        chord_tolerance: None,
        stepover: None,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.2),
        bottom_z: Height::fixed(-10.2),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        picks: Default::default(),
        stock_to_leave,
    }
}

/// Generates `op` with the catalog `tool` on the bar: the cached program,
/// or the generator's refusal in its own words.
fn run(tool: &str, op: OpParams) -> Result<Toolpath, String> {
    let world = new_world();
    let mut h = History::default();
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
    // A coaxial round bar a hair over the part, laid along x, no longer than it.
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 20.4, height: 28.0 }, loc).expect("bar stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(turned_bar())));
    h.execute(&world, CreateOperation::new(&world, "OP", tool, SrcRef::Entity("bar".into()), op).expect("create"));
    match GenerateOperation::new(&world, "OP") {
        Ok(g) => h.execute(&world, g),
        Err(CommandError::Machining(msg)) => return Err(msg),
        Err(e) => panic!("{tool}: {e:?}"),
    }
    let e = model::find_by_name(&world, "OP").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    Ok(model::toolpath_of(&world, &e).expect("cached"))
}

fn generated(tool: &str) -> Toolpath {
    run(tool, params(0.0, 0.0)).unwrap_or_else(|e| panic!("{tool} generates: {e}"))
}

/// The verifier judged the real cutter: no gouge, nothing "not judged",
/// and the only blocking finding is the rest it does not measure yet.
fn judged_clean_and_held(c: &Toolpath, tool: &str) {
    let gouge: Vec<_> = c.warnings.iter().filter(|w| matches!(w, Warning::Gouge { .. } | Warning::Envelope { .. })).collect();
    assert!(gouge.is_empty(), "{tool}: the real cutter gouges: {gouge:?}");
    let unjudged: Vec<_> = c.warnings.iter().filter(|w| matches!(w, Warning::EnvelopeUnjudged { .. })).collect();
    assert!(unjudged.is_empty(), "{tool}: the program is read, not skipped: {unjudged:?}");
    assert!(c.warnings.iter().any(|w| matches!(w, Warning::RestUnjudged { .. }) && w.blocks_post()), "{tool}: the rest holds the post: {:?}", c.warnings);
    let other: Vec<_> = c.warnings.iter().filter(|w| w.blocks_post() && !matches!(w, Warning::RestUnjudged { .. })).collect();
    assert!(other.is_empty(), "{tool}: no other blocking finding: {other:?}");
    assert!(c.path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count() > 500, "{tool}: the passes cut");
}

#[test]
fn a_flat_end_mill_finishes_the_turned_bar_judged_on_its_real_shape() {
    let c = generated("EM-0600-4FL");
    judged_clean_and_held(&c, "EM-0600-4FL");
    assert!(c.path.notes.iter().any(|n| n.contains("cut with a flat end mill")), "{:?}", c.path.notes);
}

#[test]
fn a_bull_nose_finishes_the_turned_bar_judged_on_its_real_shape() {
    let c = generated("BB-0600-R1");
    judged_clean_and_held(&c, "BB-0600-R1");
    assert!(c.path.notes.iter().any(|n| n.contains("cut with a bull-nose tool")), "{:?}", c.path.notes);
}

fn refusal(tool: &str, op: OpParams) -> String {
    match run(tool, op) {
        Err(msg) => msg,
        Ok(_) => panic!("{tool}: expected a refusal by name"),
    }
}

#[test]
fn a_stock_to_leave_with_a_flat_end_mill_is_refused_by_name() {
    let msg = refusal("EM-0600-4FL", params(0.2, 0.0));
    assert!(msg.contains("Rotary Parallel with a flat end mill: a stock to leave"), "{msg}");
}

#[test]
fn a_lead_angle_with_a_bull_nose_is_refused_by_name() {
    let msg = refusal("BB-0600-R1", params(0.0, 5.0));
    assert!(msg.contains("Rotary Parallel with a bull-nose tool: a lead or lag angle"), "{msg}");
}


