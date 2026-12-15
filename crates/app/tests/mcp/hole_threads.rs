//! #6374 (S4): `detect_holes` names the modeled threads of the model. The
//! interface plate holds two M8x1.25 threads, each cut by a counterbore
//! (class B2). The hole on each thread axis carries the name and the state,
//! the answer has a `threads` list, and nothing is dropped: the holes, the
//! groups and the suggestions are those of a model with no record, and a
//! thread mill can still be made on the hole group (the owner's rule for S4).
//! Provenance: our own pins; the interface plate is the repo's own fixture.
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use std::path::{Path, PathBuf};

use crate::Client;
use serde_json::{Value, json};

const PLATE: &str = "plate/interface_plate_y.step";
const M8_X: [f64; 2] = [6.05701265953979, 38.0570126595398];

fn fixture(rel: &str) -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(rel);
    p.display().to_string()
}

fn holes_of(d: &Value) -> Vec<(usize, usize, Value)> {
    let mut out = Vec::new();
    for (gi, g) in d["groups"].as_array().expect("groups").iter().enumerate() {
        for (hi, h) in g["holes"].as_array().expect("holes").iter().enumerate() {
            out.push((gi, hi, h.clone()));
        }
    }
    out
}

#[test]
fn the_plate_names_its_two_threads_on_the_holes_that_hold_them() {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture(PLATE), "name": "part" }));
    let d = c.ok("detect_holes", json!({ "model": "part" }));
    assert_eq!(d["threads_checked"], json!("complete"), "{d}");
    assert_eq!(d["hole_count"], json!(14), "nothing is dropped: {d}");
    let threads = d["threads"].as_array().expect("threads");
    assert_eq!(threads.len(), 2, "{d}");
    for (t, x) in threads.iter().zip(M8_X) {
        assert_eq!(t["label"], json!("M8x1.25"), "{t}");
        assert_eq!(t["state"], json!("not_replaceable"), "{t}");
        assert_eq!(t["cause"], json!("cut by another feature"), "{t}");
        assert_eq!(t["replaced"], json!(false), "{t}");
        assert!((t["xy"][0].as_f64().expect("x") - x).abs() < 0.01, "{t}");
        assert_eq!(t["holes"].as_array().map(Vec::len), Some(1), "one hole sits on the axis: {t}");
    }
    let tagged: Vec<_> = holes_of(&d).into_iter().filter(|(_, _, h)| h.get("modeled_thread").is_some()).collect();
    assert_eq!(tagged.len(), 2, "exactly the two holes on the thread axes carry a name: {d}");
    for (_, _, h) in &tagged {
        let m = &h["modeled_thread"];
        assert_eq!((m["label"].as_str(), m["replaced"].as_bool()), (Some("M8x1.25"), Some(false)), "{h}");
        assert!(m["note"].as_str().is_some_and(|n| n.contains("not replaced")), "{h}");
        assert!(M8_X.iter().any(|x| (h["xy"][0].as_f64().expect("x") - x).abs() < 0.01), "{h}");
    }
}

#[test]
fn a_thread_mill_can_still_be_made_on_the_hole_group_of_a_modeled_thread() {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture(PLATE), "name": "part" }));
    let d = c.ok("detect_holes", json!({ "model": "part" }));
    let (gi, _, _) = holes_of(&d).into_iter().find(|(_, _, h)| h.get("modeled_thread").is_some()).expect("a tagged hole");
    // Today the thread hole reads as a through hole (its counterbore and bore);
    // S4 changes no group, so a change of this word is a change of detection.
    assert_eq!(d["groups"][gi]["hole_type"], json!("through"), "the hole stays in the group it was in: {d}");
    eprintln!("group of the thread hole: {} {}", d["groups"][gi]["diameter"], d["groups"][gi]["suggested_operation"]);
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("add_tool", json!({ "catalog": "DR-0680" }));
    c.ok("add_tool", json!({ "catalog": "TM-0600-P125" }));
    // The usual order: a drill opens the hole, then the thread mill cuts it.
    let drill = c.ok("detect_holes", json!({ "model": "part", "create": [gi], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    assert_eq!(drill["created"][0]["kind"], json!("Drill"), "{drill}");
    let made = c.ok("detect_holes", json!({ "model": "part", "create": [gi], "operations": [{ "kind": "Thread", "tool": "TM-0600-P125", "name": "Mill" }] }));
    let created = &made["created"][0];
    assert_eq!(created["kind"], json!("Thread"), "{made}");
    assert_eq!(created["hole_type"], json!("through"), "{made}");
    assert_eq!(created["holes"], d["groups"][gi]["count"], "{made}");
    // What the generator and the check say. No check is changed by S4: the
    // modeled crests make the thread mill read unsafe until the replace slice.
    let (err, generated) = c.call("generate", json!({}));
    assert!(!err, "{generated}");
    let rows = generated["generated"].as_array().expect("generated");
    let status = |name: &str| rows.iter().find(|r| r["name"] == json!(name)).map(|r| r["status"].clone());
    assert_eq!(status("Open"), Some(json!("ok")), "{generated}");
    assert_eq!(status("Mill"), Some(json!("unsafe")), "the thread mill is named unsafe, not dropped: {generated}");
    let (err, verified) = c.call("verify", json!({}));
    assert!(!err, "{verified}");
    let gouge = verified["findings"].as_array().expect("findings").iter().any(|f| f["op"] == json!("Mill") && f["kind"] == json!("gouge"));
    assert!(gouge, "the check still flags the modeled crests (S4 loosens nothing): {verified}");
}

#[test]
fn a_model_with_no_step_text_says_not_applicable() {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": fixture("cube.stl"), "name": "part" }));
    let d = c.ok("detect_holes", json!({ "model": "part" }));
    assert_eq!(d["threads_checked"], json!("not_applicable"), "{d}");
    assert_eq!(d["threads"], json!([]), "{d}");
    assert!(d["threads_reason"].as_str().is_some_and(|r| r.contains("no STEP text")), "{d}");
}
