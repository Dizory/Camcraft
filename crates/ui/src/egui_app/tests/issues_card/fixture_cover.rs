//! #6372: the Fixture check names the bodies it covered, and never more
//! than it judged: a check that did not run covers nothing, a setup with no
//! judged operation covers none of its bodies, and a model with no geometry
//! is named as not checked. The readout line and the Checks row show it.
//! Gate map: covers ui::egui_app::issues_card (fixture_cover, checks, checks_cache).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, ImportModel, LoadMachine, SetStock, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use crate::egui_app::issues_card::checks::{Check, Verdict};
use crate::egui_app::issues_card::fixture_cover::Cover;
use crate::state::State;

const TOOL: &str = "EM-0400-2FL";

/// A mill with a table, one faced operation, a clamp the face does not touch, and
/// (when `ghost`) a tagged model with no facets.
fn job(machine: bool, ghost: bool) -> State {
    let mut state = State::new();
    let (w, hist) = (&state.world, &mut state.history);
    hist.execute(w, SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    hist.execute(w, AddTool::new(w, TOOL, tool).expect("add tool"));
    if machine {
        let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
        let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
        hist.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("document machine"));
    }
    hist.execute(w, CreateSetup::new(w, None, None).expect("setup"));
    hist.execute(w, ImportModel::from_mesh("clamp", cube(Point3::new(100.0, 100.0, 0.0), Point3::new(110.0, 110.0, 10.0))));
    hist.execute(w, TagFixture::new(w, "clamp", None).expect("tag"));
    if ghost {
        hist.execute(w, ImportModel::from_mesh("ghost", Mesh::from_facets(Vec::new())));
        hist.execute(w, TagFixture::new(w, "ghost", None).expect("tag"));
    }
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    hist.execute(w, CreateOperation::new(w, "Face1", TOOL, SrcRef::Stock, face).expect("create"));
    hist.execute(w, GenerateOperation::new(w, "Face1").expect("generate"));
    state
}

fn read(state: &mut State) -> (Verdict, Cover, String) {
    let rows = state.check_rows();
    let verdict = rows.iter().find(|r| r.check == Check::Fixture).map(|r| r.verdict).expect("a Fixture row");
    let cover = &state.checks_cache.cover;
    (verdict, cover.cover(), cover.names_text())
}

#[test]
fn a_passed_check_names_each_body_it_judged() {
    let mut state = job(true, false);
    let (verdict, cover, names) = read(&mut state);
    assert_eq!(verdict, Verdict::Passed, "{names}");
    assert_eq!(cover, Cover { checked: 2, not_checked: 0 }, "the clamp and the table: {names}");
    assert!(names.contains("clamp") && names.contains("Machine/Table"), "{names}");
    assert_eq!(cover.short(), "2 bodies checked");
}

#[test]
fn a_model_with_no_geometry_is_named_as_not_checked() {
    let mut state = job(true, true);
    let (verdict, cover, names) = read(&mut state);
    assert_eq!(verdict, Verdict::Passed, "{names}");
    assert_eq!(cover, Cover { checked: 2, not_checked: 1 }, "{names}");
    assert!(names.contains("Not checked: ghost (no geometry to read)"), "{names}");
    assert!(!names.split('\n').next().unwrap_or("").contains("ghost"), "the checked line never lists it: {names}");
    assert_eq!(cover.short(), "2 of 3 bodies checked");
}

#[test]
fn a_check_that_did_not_run_covers_no_body() {
    // No machine: the Fixture row did not run, so nothing was judged.
    let mut state = job(false, false);
    let (verdict, cover, names) = read(&mut state);
    assert_eq!(verdict, Verdict::DidNotRun);
    assert_eq!(cover.checked, 0, "{names}");
    assert_eq!(cover.not_checked, 1, "{names}");
    assert!(names.contains("Not checked: clamp (the check did not run)"), "{names}");
}

#[test]
fn a_setup_with_no_judged_operation_covers_none_of_its_bodies() {
    let mut state = job(true, false);
    // A second setup with a clamp of its own and no operation.
    let (w, hist) = (&state.world, &mut state.history);
    hist.execute(w, CreateSetup::new(w, None, None).expect("setup 2"));
    hist.execute(w, ImportModel::from_mesh("vise2", cube(Point3::new(200.0, 0.0, 0.0), Point3::new(210.0, 10.0, 10.0))));
    hist.execute(w, TagFixture::new(w, "vise2", Some("Setup2")).expect("tag"));
    let (_, cover, names) = read(&mut state);
    assert!(names.contains("Not checked: vise2 (no operation of its setup was judged)"), "{names}");
    assert!(cover.not_checked >= 1 && names.contains("Checked: "), "{names}");
}

#[test]
fn the_readout_line_shows_the_count_beside_the_verdict() {
    let mut state = job(true, true);
    let (v, cover, _) = read(&mut state);
    let t = crate::sim_readout::Tail { wcs: None, deepest: None, fixture: Some((v, cover)), unit: camcraft_app::units::Unit::Millimeters };
    assert_eq!(crate::sim_readout::tail_text(&t), "Fixture passed (2 of 3 bodies checked)");
}
