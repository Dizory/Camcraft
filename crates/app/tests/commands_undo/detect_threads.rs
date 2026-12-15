//! #6374 (S4): `detect_threads` scans the STEP text of a model again and
//! lands the record as one undo step; `detect_holes` says "threads not
//! checked" for a model with no record, and never reads that as "no
//! threads". A scan that would not stand on the facets of the model is
//! refused by name.
//! Provenance: our own pins over the repo's own plate fixture.

use std::path::{Path, PathBuf};

use camcraft_app::commands::{History, ImportModel, UpdateModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::mcp::answer_live;
use camcraft_app::modeled_threads::{Read, put_raw, raw, read};
use camcraft_app::model;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

fn plate() -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    p.display().to_string()
}

/// One live tool call: whether it failed, and its answer (or its text).
fn call(world: &World, history: &mut History, name: &str, args: Value) -> (bool, Value) {
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply: Value = serde_json::from_str(&answer_live(world, history, None, &line.to_string()).reply.expect("a reply")).expect("json");
    let failed = reply["result"]["isError"].as_bool().unwrap_or(true);
    let body = if failed { reply["result"]["content"][0]["text"].clone() } else { reply["result"]["structuredContent"].clone() };
    (failed, body)
}

fn plate_without_record() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::new(Path::new(&plate())).expect("the plate reads").renamed("part"));
    let e = model::find_by_name(&world, "part").expect("the model");
    put_raw(&world, &e, None);
    assert!(matches!(read(&world, &e), Read::Missing));
    (world, h)
}

#[test]
fn detect_threads_lands_the_record_of_a_model_with_none_in_one_undo_step() {
    let (world, mut h) = plate_without_record();
    let (_, l) = call(&world, &mut h, "list_threads", json!({ "model": "part" }));
    assert_eq!(l["checked"], json!("not_checked"), "{l}");
    let (failed, d) = call(&world, &mut h, "detect_threads", json!({ "model": "part" }));
    assert!(!failed, "{d}");
    assert_eq!((d["checked"].as_str(), d["ranges_valid"].as_bool()), (Some("complete"), Some(true)), "{d}");
    assert_eq!(d["threads"].as_array().map(Vec::len), Some(2), "{d}");
    assert_eq!(d["threads"][0]["label"], json!("M8x1.25"), "{d}");
    let e = model::find_by_name(&world, "part").expect("the model");
    assert!(raw(&world, &e).is_some());
    assert!(h.undo(&world), "one undo step");
    assert!(raw(&world, &e).is_none(), "undo puts back the model with no record");
    assert!(h.redo(&world));
    assert!(matches!(read(&world, &e), Read::Record { ranges_valid: true, .. }));
}

#[test]
fn detect_threads_refuses_a_model_whose_facets_differ_from_its_step_text() {
    let (world, mut h) = plate_without_record();
    h.execute(&world, UpdateModel::new(&world, "part", cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0))).expect("update").keeping_fidelity());
    let e = model::find_by_name(&world, "part").expect("the model");
    put_raw(&world, &e, None);
    let (failed, why) = call(&world, &mut h, "detect_threads", json!({ "model": "part" }));
    assert!(failed, "{why}");
    assert!(why.as_str().is_some_and(|t| t.contains("differ from its STEP text")), "{why}");
    assert!(raw(&world, &e).is_none(), "a refusal lands nothing");
}

#[test]
fn detect_threads_refuses_by_name_what_it_cannot_scan() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0))));
    let (failed, why) = call(&world, &mut h, "detect_threads", json!({ "model": "part" }));
    assert!(failed && why.as_str().is_some_and(|t| t.contains("no STEP text")), "{why}");
    let (failed, why) = call(&world, &mut h, "detect_threads", json!({ "model": "gone" }));
    assert!(failed && why.as_str().is_some_and(|t| t.contains("no model named")), "{why}");
}

#[test]
fn detect_holes_says_threads_not_checked_for_a_model_with_no_record() {
    let (world, mut h) = plate_without_record();
    let (failed, d) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert!(!failed, "{d}");
    assert_eq!(d["threads_checked"], json!("not_checked"), "{d}");
    assert!(d["threads_reason"].as_str().is_some_and(|r| r.contains("not checked")), "{d}");
    assert_eq!(d["threads"], json!([]), "an empty list is not 'no threads': threads_checked says so: {d}");
    assert_eq!(d["hole_count"], json!(14), "{d}");
    let any_tag = d["groups"].as_array().into_iter().flatten().flat_map(|g| g["holes"].as_array().cloned().unwrap_or_default()).any(|h| h.get("modeled_thread").is_some());
    assert!(!any_tag, "no record, no tag: {d}");
}

#[test]
fn holes_keep_their_thread_names_when_the_facet_ranges_are_void() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::new(Path::new(&plate())).expect("the plate reads").renamed("part"));
    let e = model::find_by_name(&world, "part").expect("the model");
    let same = camcraft_app::geometry::Mesh::from_shared(model::facets_of(&world, &e).expect("facets"));
    h.execute(&world, UpdateModel::new(&world, "part", same).expect("update").keeping_fidelity());
    assert!(matches!(read(&world, &e), Read::Record { ranges_valid: false, .. }));
    let (failed, d) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert!(!failed, "{d}");
    assert_eq!(d["threads_ranges_valid"], json!(false), "{d}");
    let tagged = d["groups"].as_array().into_iter().flatten().flat_map(|g| g["holes"].as_array().cloned().unwrap_or_default()).filter(|h| h.get("modeled_thread").is_some()).count();
    assert_eq!(tagged, 2, "the zones stand while the facet ranges are void, so the names stay: {d}");
}
