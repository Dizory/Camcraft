//! #6545: the program sim's gouge refusal names the operations whose moves
//! reach the convicted cell, and a Drill that breaks through a web into a
//! counterbore the model already removes is no gouge at all.
//!
//! Gate map (#6545): covers app::posting (sim_clause) through
//! app::posting_sim (the gouge clause and its op naming) and
//! app::stock_sim (the column verdict). #4812 adds app::script::api (the
//! gate's problem_ops) and app::mcp::job (the post_gate finding's op).
//!
//! Provenance: our own plate fixture, a 40 mm block with a hole from the top
//! that opens into a wider counterbore from the bottom (round holes as
//! inscribed n-gons, as an import hands them over). The issue's own MCP run
//! of the public plate found the false-gouge guess wrong (see the decision
//! file); no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Mesh;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::sim_clause;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{mcp::Server, project};
use flecs_ecs::prelude::World;
use serde_json::{json, Value};

mod common;
use common::solid_part::{cap, circle, rect, walls};

/// Plate 40 x 40 x 15: a Ø5.5 hole from the top (web 8.25..15) opening into a
/// Ø9 counterbore from the bottom (0..8.25); a blind hole when `blind`.
fn plate(blind: bool) -> Mesh {
    let o = rect(-20.0, -20.0, 20.0, 20.0);
    let h = circle((0.0, 0.0), 2.75, 96);
    let cb = circle((0.0, 0.0), 4.5, 96);
    let mut f = Vec::new();
    walls(&o, 0.0, 15.0, true, &mut f);
    cap(&o, Some(&h), 15.0, true, &mut f);
    walls(&h, 8.25, 15.0, false, &mut f);
    if blind {
        cap(&h, None, 8.25, true, &mut f);
        cap(&o, None, 0.0, false, &mut f);
    } else {
        cap(&cb, Some(&h), 8.25, false, &mut f);
        walls(&cb, 0.0, 8.25, false, &mut f);
        cap(&o, Some(&cb), 0.0, false, &mut f);
    }
    Mesh::from_facets(f)
}

fn drill_op(at: (f64, f64), through: bool, bottom: Option<f64>) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(22.0),
        bottom_z: bottom.map(Height::fixed),
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 130.0,
        plunge_feed: 100.0,
        holes: vec![Hole {
            xy: Point2::new(at.0, at.1),
            radius: 2.75,
            entry_z: 15.0,
            floor_z: if through { 0.0 } else { 8.25 },
            through,
            stepped: false,
        }],
        cross: Vec::new(),
        picks: Default::default(),
    }
}

fn world_with(mesh: Mesh) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let loc = Location { pos: camcraft_app::geometry::Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, loc).expect("stock"));
    let mut t = catalog().into_iter().find(|(n, _)| *n == "DR-0550").map(|(_, t)| t).expect("catalog");
    t.flute_len = 30.0; // reach past the 15 mm part: the reach law speaks first otherwise
    h.execute(&world, AddTool::new(&world, "DR-0550", t).expect("tool"));
    (world, h)
}

fn add(world: &World, h: &mut History, name: &str, params: OpParams) {
    h.execute(world, CreateOperation::new(world, name, "DR-0550", SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = model::find_by_name(world, name).expect("op");
    assert!(model::toolpath_of(world, &e).is_some(), "{name} carries a cached path");
}

#[test]
fn a_through_drill_that_breaks_into_the_modelled_counterbore_is_no_gouge() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D1", drill_op((0.0, 0.0), true, None));
    let clause = sim_clause(&world);
    assert_eq!(clause.problem, None, "the drill exits into volume the model removes: {clause:?}");
}

#[test]
fn a_drill_off_its_hole_is_a_gouge_that_names_its_operation_and_position() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D1", drill_op((6.0, 0.0), true, None));
    let problem = sim_clause(&world).problem.expect("a cut into the web is refused");
    assert!(problem.starts_with("gouge: program cuts below the model in "), "{problem}");
    assert!(problem.contains(" at ("), "the position stays: {problem}");
    assert!(problem.contains("reached by D1"), "the operation is named: {problem}");
}

#[test]
fn a_drill_past_a_blind_floor_names_its_operation() {
    let (world, mut h) = world_with(plate(true));
    add(&world, &mut h, "D1", drill_op((0.0, 0.0), false, Some(5.0)));
    let problem = sim_clause(&world).problem.expect("a cut under the blind floor is refused");
    assert!(problem.contains("reached by D1"), "{problem}");
}

#[test]
fn only_the_operation_that_reaches_the_cell_is_named() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D2", drill_op((0.0, 0.0), true, None));
    add(&world, &mut h, "D1", drill_op((6.0, 0.0), true, None));
    let problem = sim_clause(&world).problem.expect("the off-hole drill is refused");
    assert!(problem.contains("reached by D1"), "{problem}");
    assert!(!problem.contains("D2"), "the clean drill is not blamed: {problem}");
}

/// #4812: the MCP `verify` post_gate findings of `world`, saved and opened
/// by a fresh server the way a client meets it.
fn mcp_gate_findings(world: &World, tag: &str) -> Vec<Value> {
    let mut doc = std::env::temp_dir();
    doc.push(format!("camcraft-gouge-op-{tag}-{}.camproj", std::process::id()));
    project::save(world, &doc).expect("save the fixture");
    let mut server = Server::new();
    let mut call = |id: i64, tool: &str, args: Value| {
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": tool, "arguments": args } });
        let reply = server.handle(&msg).expect("a request gets a response");
        assert_ne!(reply["result"]["isError"], json!(true), "{tool}: {reply}");
        reply["result"]["structuredContent"].clone()
    };
    call(1, "open_project", json!({ "path": doc.display().to_string() }));
    let report = call(2, "verify", json!({}));
    let _ = std::fs::remove_file(&doc);
    let rows = report["findings"].as_array().cloned().unwrap_or_default();
    rows.into_iter().filter(|f| f["kind"] == json!("post_gate")).collect()
}

/// The one gouge finding of `findings`.
fn gouge_finding(findings: &[Value]) -> &Value {
    let gouges: Vec<&Value> =
        findings.iter().filter(|f| f["message"].as_str().is_some_and(|m| m.starts_with("gouge: program cuts below the model"))).collect();
    assert_eq!(gouges.len(), 1, "one gouge problem: {findings:?}");
    gouges[0]
}

#[test]
fn the_mcp_gouge_finding_gives_the_one_operation_that_reaches_the_cell() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D2", drill_op((0.0, 0.0), true, None));
    add(&world, &mut h, "D1", drill_op((6.0, 0.0), true, None));
    let findings = mcp_gate_findings(&world, "one");
    let f = gouge_finding(&findings);
    assert!(f["message"].as_str().is_some_and(|m| m.contains("reached by D1")), "{f}");
    assert_eq!(f["op"], json!("D1"), "the one op named rides in op: {f}");
    assert_eq!(f["ops"], json!(["D1"]), "{f}");
    assert_eq!(f["blocks_post"], json!(true), "the gate blocks as before: {f}");
}

#[test]
fn the_mcp_gouge_finding_does_not_pick_one_of_several_operations() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D1", drill_op((6.0, 0.0), true, None));
    add(&world, &mut h, "D3", drill_op((6.0, 0.0), true, None));
    let findings = mcp_gate_findings(&world, "two");
    let f = gouge_finding(&findings);
    assert_eq!(f["op"], Value::Null, "two ops reach the cell: no guess: {f}");
    assert_eq!(f["ops"], json!(["D1", "D3"]), "both are listed, in program order: {f}");
}
