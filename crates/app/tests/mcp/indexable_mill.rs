//! #6543: an MCP job creates an indexable face mill from a library body
//! and insert and faces a plate with it; a lead angle the insert cannot
//! give, a bad seat count, a wrong insert and an unknown body are refused
//! by name and leave the document as it was; one undo removes the mill.
//!
//! Provenance: our own fixture over plain facing practice; no vendor
//! material consulted.
//!
//! Gate map: in the `mcp` suite (crates/app/tests/mcp.rs).

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

const BODY: &str = "builtin:body:face-mill-50-se1204";
const INSERT: &str = "builtin:insert:SEHT120408";

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        let mut c = Self { server: Server::new(), next: 1 };
        c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
        c
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.server.handle(&msg).expect("a request gets a response")
    }

    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let reply = self.request("tools/call", json!({ "name": name, "arguments": args }));
        let result = &reply["result"];
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
        let is_err = result["isError"] == json!(true);
        let body = if is_err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() };
        (is_err, body)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        let (err, body) = self.call(name, args);
        assert!(err, "{name} should have refused, got {body}");
        body.as_str().unwrap_or_default().to_owned()
    }

    fn tools(&mut self) -> Vec<Value> {
        self.ok("get_job", json!({}))["tools"].as_array().cloned().unwrap_or_default()
    }

    fn tool(&mut self, name: &str) -> Value {
        self.tools().into_iter().find(|t| t["name"] == json!(name)).unwrap_or_else(|| panic!("no tool {name}"))
    }
}

fn mill(tool: &str) -> Value {
    json!({ "tool": tool, "body": BODY, "insert": INSERT })
}

#[test]
fn an_mcp_job_creates_a_face_mill_and_faces_a_plate() {
    let mut c = Client::new();
    let made = c.ok("create_indexable_mill", mill("FM50"));
    assert_eq!(made["seats"], json!(5), "the body's own seat count: {made}");
    let t = c.tool("FM50");
    assert_eq!(t["indexable"]["lead_angle_deg"], json!(45.0), "{t}");
    assert!(t["number"].is_null() || t.get("number").is_none(), "no tool number is assigned: {t}");

    let job = json!({
        "stock": { "dx": 80.0, "dy": 60.0, "dz": 20.0 },
        "top_z": 0.0, "final_z": -1.5, "stepdown": 0.5, "stepover": 30.0,
        "tool": "FM50", "feed": 900.0, "plunge_feed": 250.0,
    });
    c.ok("face_to_size", job);
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = c.ok("verify", json!({}));
    assert_eq!(ver["ok"], json!(true), "{ver}");

    // The assembly view judges the same stack the tool was derived from.
    let asm = c.ok("get_tool_assembly", json!({ "tool": "FM50" }));
    assert_eq!(asm["nodes"][0]["component"], json!(BODY), "{asm}");

    // Undo the generate and the face, then the mill: nothing of it stays.
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    assert!(c.tools().iter().all(|t| t["name"] != json!("FM50")), "one undo removes the mill");
}

#[test]
fn a_lead_angle_is_stored_and_changes_the_cutting_diameter() {
    let mut c = Client::new();
    let mut a = mill("FM60");
    a["lead_angle_deg"] = json!(60.0);
    c.ok("create_indexable_mill", a);
    let t60 = c.tool("FM60");
    c.ok("create_indexable_mill", mill("FM45"));
    let t45 = c.tool("FM45");
    assert_eq!(t60["indexable"]["lead_angle_deg"], json!(60.0), "{t60}");
    assert_eq!(t45["indexable"]["lead_angle_deg"], json!(45.0), "{t45}");
    let d = |t: &Value| t["diameter"].as_f64().expect("diameter");
    assert!(d(&t45) > d(&t60), "45 reaches wider than 60: {} {}", d(&t45), d(&t60));
}

#[test]
fn hostile_requests_are_refused_by_name_and_change_nothing() {
    let mut c = Client::new();
    let before = c.tools().len();
    for bad in [json!(0.0), json!(-5.0), json!(90.5), json!(1e300), json!("45"), json!(true)] {
        let mut a = mill("X");
        a["lead_angle_deg"] = bad.clone();
        let msg = c.refused("create_indexable_mill", a);
        assert!(msg.contains("lead_angle_deg"), "{bad}: {msg}");
    }
    // A round insert has no lead angle.
    let msg = c.refused(
        "create_indexable_mill",
        json!({ "tool": "R", "body": "builtin:body:round-insert-32-rpmt1204", "insert": "builtin:insert:RPMT1204M0-AL", "lead_angle_deg": 45.0 }),
    );
    assert!(msg.contains("round insert has no lead angle"), "{msg}");
    // A wide corner: the trigon's 160 degrees and 30 degrees add up to more than 180.
    let msg = c.refused(
        "create_indexable_mill",
        json!({ "tool": "H", "body": "builtin:body:high-feed-32-wnmu0604", "insert": "builtin:insert:WNMU060408", "lead_angle_deg": 30.0 }),
    );
    assert!(msg.contains("more than 180"), "{msg}");
    // Bad seat counts, wrong insert, unknown body, empty name.
    for seats in [json!(0), json!(-1), json!(33), json!(2.5), json!("4")] {
        let mut a = mill("X");
        a["seats"] = seats.clone();
        let msg = c.refused("create_indexable_mill", a);
        assert!(msg.contains("seats"), "{seats}: {msg}");
    }
    let msg = c.refused("create_indexable_mill", json!({ "tool": "X", "body": BODY, "insert": "builtin:insert:APMT113508" }));
    assert!(msg.contains("does not fit"), "{msg}");
    let msg = c.refused("create_indexable_mill", json!({ "tool": "X", "body": "no-such-body", "insert": INSERT }));
    assert!(msg.contains("no-such-body"), "{msg}");
    let msg = c.refused("create_indexable_mill", json!({ "tool": "X", "body": INSERT, "insert": INSERT }));
    assert!(msg.contains("no indexable cutter body facts"), "{msg}");
    assert_eq!(c.tools().len(), before, "a refusal changes nothing");
    // A duplicate name is refused too.
    c.ok("create_indexable_mill", mill("FM"));
    let msg = c.refused("create_indexable_mill", mill("FM"));
    assert!(!msg.is_empty());
    assert_eq!(c.tools().len(), before + 1);
}
