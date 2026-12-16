//! #6374 (S4): the thread note on the rows of a background `generate`. The
//! rows hold the same fields as the rows of a synchronous generate, notes
//! apart, and a row's notes are made when the row lands, so an operation
//! that is deleted and made again while a later one runs keeps the notes
//! of the operation whose verdict the row holds.
//!
//! Provenance: our own tests over our own server; the interface plate is the repo's own fixture.
//!
//! Gate map: covers app::mcp (background, op_thread_notes).

use super::*;

fn plate() -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step").display().to_string()
}

fn strip(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.iter().filter(|(k, _)| k.as_str() != "modeled_thread_notes").map(|(k, x)| (k.clone(), strip(x))).collect()),
        Value::Array(a) => Value::Array(a.iter().map(strip).collect()),
        other => other.clone(),
    }
}

/// The plate with an "Open" Drill and a "Mill" Thread on the threaded group.
fn plate_session() -> (Session, i64) {
    let s = Session::start();
    s.ok(1, "import_model", json!({ "path": plate(), "name": "part" }));
    let d = s.ok(2, "detect_holes", json!({ "model": "part" }));
    let group = d["groups"].as_array().expect("groups").iter().position(|g| g["holes"].as_array().is_some_and(|h| h.iter().any(|x| x.get("modeled_thread").is_some()))).expect("a threaded group");
    s.ok(3, "set_stock", json!({ "from_model": "part" }));
    s.ok(4, "add_tool", json!({ "catalog": "DR-0680" }));
    s.ok(5, "add_tool", json!({ "catalog": "TM-0600-P125" }));
    s.ok(6, "detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    s.ok(7, "detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Thread", "tool": "TM-0600-P125", "name": "Mill" }] }));
    (s, i64::try_from(group).expect("group"))
}

#[test]
fn the_background_rows_equal_the_synchronous_rows_and_carry_the_same_notes() {
    let (s, group) = plate_session();
    s.call(10, "generate", json!({}));
    s.release();
    s.release();
    let done = s.next();
    assert_eq!(done["id"], json!(10), "{done}");
    let rows = done["result"]["structuredContent"]["generated"].clone();
    s.finish();
    let mut c = crate::Client::new();
    c.ok("import_model", json!({ "path": plate(), "name": "part" }));
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("add_tool", json!({ "catalog": "DR-0680" }));
    c.ok("add_tool", json!({ "catalog": "TM-0600-P125" }));
    c.ok("detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    c.ok("detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Thread", "tool": "TM-0600-P125", "name": "Mill" }] }));
    let sync = c.ok("generate", json!({}))["generated"].clone();
    assert_eq!(rows, sync, "the background rows are the synchronous rows, notes included");
    assert!(rows.to_string().matches("modeled_thread_notes").count() == 2, "both operations hold the threaded holes: {rows}");
    assert_eq!(strip(&rows).to_string().matches("modeled_thread_notes").count(), 0);
}

#[test]
fn a_row_keeps_its_own_notes_when_its_operation_is_made_again_while_a_later_one_runs() {
    let (s, group) = plate_session();
    s.call(10, "generate", json!({}));
    s.release();
    // "Open" lands first. Wait until it has.
    let deadline = std::time::Instant::now() + Duration::from_secs(120);
    let mut id = 20;
    loop {
        id += 1;
        let job = s.ok(id, "get_job", json!({}));
        let landed = job["operations"].as_array().expect("operations").iter().any(|o| o["name"] == json!("Open") && o["status"] != json!("never"));
        if landed {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "Open did not land");
        std::thread::yield_now();
    }
    // While "Mill" is held: "Open" is deleted and made again on a group with no thread.
    s.ok(40, "delete_operation", json!({ "name": "Open" }));
    let d = s.ok(41, "detect_holes", json!({ "model": "part" }));
    let plain = d["groups"].as_array().expect("groups").iter().position(|g| g["holes"].as_array().is_some_and(|h| h.iter().all(|x| x.get("modeled_thread").is_none()))).expect("a plain group");
    assert_ne!(i64::try_from(plain).expect("index"), group);
    s.ok(42, "detect_holes", json!({ "model": "part", "create": [plain], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    s.release();
    let done = s.next();
    assert_eq!(done["id"], json!(10), "{done}");
    let rows = done["result"]["structuredContent"]["generated"].as_array().expect("rows").clone();
    let open = rows.iter().find(|r| r["key"] == json!("Open")).expect("the first row");
    assert!(open["modeled_thread_notes"].as_array().is_some_and(|n| n.len() == 2), "the row keeps the notes of the operation it describes: {open}");
    s.finish();
}
