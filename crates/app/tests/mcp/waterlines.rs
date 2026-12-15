//! 3D Finish `waterlines` MCP round-trip (moved out of `mcp.rs` to keep `mcp.rs` under its line budget).
//! #7072: a path whose generator marked a note as lost coverage reads `incomplete`, with the
//! notes in `lost_coverage`, in generate, get_job and verify, and after a save and a load;
//! a path with only information notes (a rough that substitutes its entries) stays `ok`.
//! Provenance: existing test from `crates/app/tests/mcp.rs`; our own box fixtures.
//!
//! Gate map (#7072): covers app::script (op_view, mark_incomplete), app::mcp (generate,
//! get_job, verify), app::project (PathDto lost), app::operation (lost_of).

use super::{Client, tmp_dir, write_box_stl};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::{model, operation, project, world};
use serde_json::{json, Value};

#[test]
fn waterlines_rides_list_add_edit_generate_and_undo() {
    let dir = tmp_dir("waterlines_mcp");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let kinds = c.ok("list_operation_types", json!({ "kind": "3D Finish" }));
    let fields = kinds["kinds"][0]["fields"].as_array().expect("fields array");
    let wf = fields.iter().find(|f| f["name"] == "waterlines").expect("waterlines listed");
    assert_eq!(wf["type"], json!("boolean"));
    assert_eq!(wf["default"], json!(true));

    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    let add = c.ok("add_operation", json!({ "kind": "3D Finish", "tool": "BN-0600" }));
    let op = add["operation"].as_str().expect("op name").to_string();
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["params"]["finish3d"]["waterlines"], json!(true));

    let edit = c.ok("edit_operation", json!({ "name": op, "params": { "waterlines": false } }));
    assert_eq!(edit["params"]["finish3d"]["waterlines"], json!(false));
    let bad = c.refused("edit_operation", json!({ "name": op, "params": { "waterlines": "off" } }));
    assert!(!bad.is_empty());

    let generated = c.ok("generate", json!({}));
    // #7072: the uncut steep flanks are lost coverage, so the path is not `ok`.
    assert_eq!(generated["generated"][0]["status"], json!("incomplete"), "{generated}");
    let notes = generated["generated"][0]["notes"]
        .as_array()
        .expect("notes exposed in generate output");
    assert!(
        notes.iter().any(|n| n.as_str().is_some_and(|s| s.starts_with(camcraft_app::finishing3d::WATERLINES_OFF_NOTE))),
        "uncut steep flanks note must surface in generate output: {notes:?}"
    );

    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["params"]["finish3d"]["waterlines"], json!(true));

    let add_off = c.ok("add_operation", json!({
        "kind": "3D Finish",
        "name": "FinishOff",
        "tool": "BN-0600",
        "params": { "waterlines": false }
    }));
    assert_eq!(add_off["operation"], json!("FinishOff"));
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][1]["params"]["finish3d"]["waterlines"], json!(false));
    let _ = std::fs::remove_dir_all(&dir);
}

/// An STL of closed boxes, each `(min, max)`.
fn write_boxes_stl(path: &std::path::Path, boxes: &[([f64; 3], [f64; 3])]) {
    let mut s = String::from("solid part\n");
    for (lo, hi) in boxes {
        for t in cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2])).facets.iter() {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for p in [t.a, t.b, t.c] {
                s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
            }
            s.push_str("  endloop\n endfacet\n");
        }
    }
    s.push_str("endsolid part\n");
    std::fs::write(path, s).expect("write stl");
}

fn first_row(answer: &Value, list: &str) -> Value {
    answer[list].as_array().and_then(|ops| ops.first()).cloned().unwrap_or_else(|| panic!("no row in {list}: {answer}"))
}

/// Save the job and load it into a fresh world: the status and the lost
/// notes of the loaded path, without a new generation.
fn reloaded(c: &mut Client, dir: &std::path::Path, op: &str) -> (operation::OpStatus, Vec<String>) {
    let saved = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": saved.display().to_string() }));
    let w = world::new_world();
    project::load(&w, &saved).expect("load the saved job");
    let e = model::find_by_name(&w, op).expect("the operation");
    (operation::status_of(&w, &e), operation::lost_of(&w, &e))
}

#[test]
fn refused_ring_entries_read_incomplete_with_the_lost_notes() {
    let dir = tmp_dir("lost_coverage_rings");
    let stl = dir.join("canopy.stl");
    // A pedestal with a bridge roof that overhangs it: the rings under the
    // roof have no clear plunge column, so the waterline refuses them.
    write_boxes_stl(&stl, &[
        ([-8.0, -8.0, 0.0], [8.0, 8.0, 8.0]),
        ([-2.0, 2.0, 8.0], [2.0, 8.0, 12.0]),
        ([-2.0, -9.0, 12.0], [2.0, 8.0, 16.0]),
    ]);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 18.0 } }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    let add = c.ok("add_operation", json!({ "kind": "3D Finish", "tool": "BN-0600", "params": { "pattern": "waterline" } }));
    let op = add["operation"].as_str().expect("op name").to_string();

    let made = first_row(&c.ok("generate", json!({})), "generated");
    assert_eq!(made["status"], json!("incomplete"), "{made}");
    let lost: Vec<String> = serde_json::from_value(made["lost_coverage"].clone()).expect("the lost notes");
    assert!(lost.iter().any(|n| n.starts_with("rings: ") && n.contains("ring entries refused")), "{made}");
    let notes: Vec<String> = serde_json::from_value(made["notes"].clone()).expect("the notes");
    assert!(lost.iter().all(|n| notes.contains(n)), "each lost note is also a note: {made}");

    let job = first_row(&c.ok("get_job", json!({})), "operations");
    assert_eq!((&job["status"], &job["lost_coverage"]), (&json!("incomplete"), &json!(lost)), "{job}");
    let v = first_row(&c.ok("verify", json!({ "name": op })), "operations");
    assert_eq!(v["status"], json!("incomplete"), "{v}");

    let (status, kept) = reloaded(&mut c, &dir, &op);
    assert_eq!(status, operation::OpStatus::Ok, "the loaded path is current");
    assert_eq!(kept, lost, "the loaded path keeps the lost notes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rough_with_information_notes_only_stays_ok() {
    let dir = tmp_dir("lost_coverage_rough");
    let stl = dir.join("block.stl");
    // A 40 x 40 x 4 block under a 40 x 40 x 12 stock: the rough clears the
    // stock from Z 12 down to the block top (within the shank reach), and a
    // tool that is not centre-cutting enters each level from the air beside
    // the stock. That entry is a note, and it leaves no material.
    write_boxes_stl(&stl, &[([-20.0, -20.0, 0.0], [20.0, 20.0, 4.0])]);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 12.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok("edit_tool", json!({ "name": "EM-0600-4FL", "patch": { "center_cutting": false } }));
    let params = json!({
        "top_z": { "reference": "fixed", "offset": 12.0 }, "bottom_z": { "reference": "fixed", "offset": 4.0 }, "entry": "plunge"
    });
    let add = c.ok("add_operation", json!({ "kind": "3D Pocket", "tool": "EM-0600-4FL", "params": params }));
    let op = add["operation"].as_str().expect("op name").to_string();
    eprintln!("rough op: {add}");
    let made = first_row(&c.ok("generate", json!({ "name": op })), "generated");
    eprintln!("rough: {made}");
    assert_eq!(made["status"], json!("ok"), "{made}");
    assert!(made.get("lost_coverage").is_none(), "{made}");
    let notes = made["notes"].as_array().map_or(0, Vec::len);
    assert!(notes > 0, "the rough states its entries: {made}");
    let job = first_row(&c.ok("get_job", json!({})), "operations");
    assert_eq!(job["status"], json!("ok"), "{job}");
    assert!(job.get("lost_coverage").is_none(), "{job}");
    let _ = std::fs::remove_dir_all(&dir);
}
