//! #8127: a Face refuses a stepover that its tool does not clear in one
//! row, and nothing posts. The document is the issue's: a 40 x 30 x 10
//! block in a 40 x 30 x 12 stock, faced on the stock at Z 10.
//!
//! Provenance: the issue's own repro; no vendor material.
//!
//! Gate map (#8127): covers app::operation::generate (the Face arm),
//! motion::machining2d::face_rows, app::posting.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

/// The seeded Face (stepover 3 mm) with Cut Z at the part top.
fn face(step: Option<f64>) -> OpParams {
    let mut p = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { stepover, cut_z, clearance_z, .. } = &mut p {
        *cut_z = Height::fixed(10.0);
        *clearance_z = Height::fixed(30.0);
        *stepover = step.unwrap_or(*stepover);
    }
    p
}

fn job(tool: Tool, params: OpParams) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 30.0, 10.0))));
    let at = Location { pos: Point3::new(20.0, 15.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 30.0, dz: 12.0 }, at).expect("stock"));
    h.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "F", "T", SrcRef::Stock, params).expect("a Face is created; generate judges it"));
    (world, h)
}

fn mill(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
}

fn refusal(world: &World) -> String {
    GenerateOperation::new(world, "F").err().map(|e| e.to_string()).expect("the Face is refused")
}

#[test]
fn a_face_stepover_wider_than_the_tool_is_refused_and_does_not_post() {
    for (tool, step, words) in [
        ("EM-0200-2FL", None, "stepover 3.000 mm leaves bands the tool cannot reach (at most 2.000 mm"),
        ("EM-0600-4FL", Some(7.0), "stepover 7.000 mm leaves bands the tool cannot reach (at most 6.000 mm"),
    ] {
        let (world, mut h) = job(mill(tool), face(step));
        let why = refusal(&world);
        assert!(why.contains(words), "{tool}: {why}");
        let out = std::env::temp_dir().join(format!("camcraft-8127-{tool}-{}.nc", std::process::id()));
        let _ = std::fs::remove_file(&out);
        assert!(posting::post_setup(&world, &out).is_err(), "{tool}: nothing posts");
        assert!(!out.exists(), "{tool}: no file is written");
        // The value that the text names is the way out.
        let at_most = if tool == "EM-0200-2FL" { 2.0 } else { 6.0 };
        h.execute(&world, EditOperationParams::new(&world, "F", face(Some(at_most))).expect("edit"));
        h.execute(&world, GenerateOperation::new(&world, "F").expect("the named limit generates"));
        let e = model::find_by_name(&world, "F").expect("op");
        assert!(model::toolpath_of(&world, &e).is_some(), "{tool}: a path is cached");
    }
}

#[test]
fn the_default_stepover_still_faces_with_a_3_mm_and_a_6_mm_tool() {
    for tool in ["EM-0300-2FL", "EM-0600-4FL"] {
        let (world, _h) = job(mill(tool), face(None));
        assert!(GenerateOperation::new(&world, "F").is_ok(), "{tool}");
    }
}

#[test]
fn a_bull_nose_face_is_held_to_its_flat() {
    // 6 mm with a 1 mm corner radius: the flat is 4 mm.
    let bull = || Tool { kind: ToolKind::BullNose, corner_r: 1.0, ..mill("EM-0600-4FL") };
    let (world, _h) = job(bull(), face(Some(5.0)));
    let why = refusal(&world);
    assert!(why.contains("stepover 5.000 mm") && why.contains("at most 4.000 mm"), "{why}");
    let (world, _h) = job(bull(), face(Some(4.0)));
    assert!(GenerateOperation::new(&world, "F").is_ok(), "the flats meet");
}
