//! MCP generation freshness regression (#2439).
//! Provenance: our own MCP contract and program-order dependency rules.
//! Gate map: covers app::script::api, app::script::generate, app::mcp::tools, app::mcp::tools::generate.

use camcraft_app::mcp::Server;
use serde_json::{json, Value};

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        Self { server: Server::new(), next: 1 }
    }

    /// The raw `result` of one tool call, error or not.
    fn call(&mut self, name: &str, args: Value) -> Value {
        let msg = json!({
            "jsonrpc": "2.0", "id": self.next, "method": "tools/call",
            "params": { "name": name, "arguments": args }
        });
        self.next += 1;
        let reply = self.server.handle(&msg).expect("request answered");
        let result = &reply["result"];
        assert!(result.is_object(), "{reply}");
        result.clone()
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let result = self.call(name, args);
        assert_ne!(result["isError"], json!(true), "{name}: {result}");
        result["structuredContent"].clone()
    }

    fn statuses(&mut self) -> Vec<String> {
        self.ok("get_job", json!({}))["operations"]
            .as_array().expect("operations")
            .iter().map(|op| op["status"].as_str().expect("status").to_owned()).collect()
    }
}

fn three_faces() -> Client {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 20.0, "dy": 20.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    for name in ["First", "Second", "Third"] {
        c.ok("add_operation", json!({ "kind": "Face", "name": name, "tool": "EM-0400-2FL" }));
    }
    c.ok("generate", json!({}));
    assert_eq!(c.statuses(), ["ok", "ok", "ok"]);
    c
}

#[test]
fn unnamed_generate_rechecks_downstream_freshness_in_program_order() {
    let mut c = three_faces();
    c.ok("edit_operation", json!({ "name": "First", "params": { "stepover": 2.0 } }));
    assert_eq!(c.statuses(), ["stale", "ok", "ok"], "downstream paths initially stay current");
    let generated = c.ok("generate", json!({}));
    assert_eq!(c.statuses(), ["ok", "ok", "ok"], "one call must leave every operation current: {generated}");
    let names: Vec<&str> = generated["generated"].as_array().expect("generated")
        .iter().map(|op| op["key"].as_str().expect("key")).collect();
    assert_eq!(names, ["First", "Second", "Third"]);
    assert_eq!(c.ok("generate", json!({}))["generated"], json!([]));
}

#[test]
fn named_generate_always_regenerates_only_the_named_operation() {
    let mut c = three_faces();
    let generated = c.ok("generate", json!({ "name": "First" }));
    assert_eq!(generated["generated"].as_array().expect("generated").len(), 1);
    assert_eq!(generated["generated"][0]["key"], json!("First"));
    c.ok("edit_operation", json!({ "name": "First", "params": { "stepover": 2.0 } }));
    c.ok("generate", json!({ "name": "First" }));
    assert_eq!(c.statuses(), ["ok", "stale", "stale"]);
}

/// An 8 x 8 mm stock, a 4 mm and a 10 mm end mill. A stock-source 2D
/// Pocket on the 10 mm tool has no position inside it, so it refuses at
/// generate (the fixture of tests/mcp/pocket_tool_fit.rs).
fn narrow_stock() -> Client {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 8.0, "dy": 8.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    c
}

fn add_wide_pocket(c: &mut Client, name: &str) {
    c.ok("add_operation", json!({ "kind": "Pocket", "name": name, "tool": "EM-1000-4FL", "params": {
        "top_z": { "reference": "fixed", "offset": 10.0 }, "bottom_z": { "reference": "fixed", "offset": 6.0 }
    } }));
}

fn error_text(reply: &Value) -> String {
    assert_eq!(reply["isError"], json!(true), "{reply}");
    reply["content"][0]["text"].as_str().expect("text").to_owned()
}

/// #6127: a refused operation does not stop an unnamed generate. Each
/// later operation is generated, and the one error names each refusal and
/// what was generated.
#[test]
fn unnamed_generate_goes_on_past_a_refusal_and_names_each_one() {
    let mut c = narrow_stock();
    for (wide, face) in [("Wide1", "After1"), ("Wide2", "After2")] {
        add_wide_pocket(&mut c, wide);
        c.ok("add_operation", json!({ "kind": "Face", "name": face, "tool": "EM-0400-2FL" }));
    }
    let reply = c.call("generate", json!({}));
    let text = error_text(&reply);
    let st = c.statuses();
    assert_ne!(st[0], "ok", "{st:?}");
    assert_eq!(st[1], "ok", "After1 is generated past the refusal: {st:?} {text}");
    assert_ne!(st[2], "ok", "{st:?}");
    assert_eq!(st[3], "ok", "After2 is generated past the refusal: {st:?} {text}");
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("generate: Wide1 - "), "{text}");
    assert!(lines.iter().any(|l| l.starts_with("Wide2 - ")), "{text}");
    assert_eq!(lines.last().copied(), Some("generated: After1, After2"), "{text}");
    // #2439: the paths generated past Wide1 read the program ahead, so they
    // go stale once Wide1 gets its own path.
    c.ok("set_operation_area", json!({ "operation": "Wide1", "area": { "containment": "outside" } }));
    c.ok("generate", json!({ "name": "Wide1" }));
    let st = c.statuses();
    assert_eq!(st[0], "ok", "{st:?}");
    assert_eq!(st[1], "stale", "{st:?}");
    assert_ne!(st[2], "ok", "{st:?}");
    assert_eq!(st[3], "stale", "{st:?}");
}

/// #6127: one refusal with nothing generated keeps the text it always had.
#[test]
fn a_lone_refusal_keeps_todays_text() {
    let mut c = narrow_stock();
    add_wide_pocket(&mut c, "Wide");
    let text = error_text(&c.call("generate", json!({})));
    // The tool table names the tool before a handler's error (#6127).
    assert!(text.starts_with("generate: Wide - "), "{text}");
    assert!(!text.contains("generated:"), "{text}");
    assert!(!text.contains('\n'), "{text}");
}

fn keys(generated: &Value) -> Vec<String> {
    generated["generated"].as_array().expect("generated")
        .iter().map(|op| op["key"].as_str().expect("key").to_owned()).collect()
}

/// #6837: `all: true` regenerates every operation, a clean one too, and
/// the whole call is one undo step: one undo gives back every earlier path,
/// and the step before it is still the last generation of three_faces.
#[test]
fn generate_all_regenerates_clean_operations_as_one_undo_step() {
    let mut c = three_faces();
    let generated = c.ok("generate", json!({ "all": true }));
    assert_eq!(keys(&generated), ["First", "Second", "Third"], "{generated}");
    assert_eq!(c.statuses(), ["ok", "ok", "ok"]);
    c.ok("undo", json!({}));
    assert_eq!(c.statuses(), ["ok", "ok", "ok"], "one undo restores every earlier clean path");
    c.ok("undo", json!({}));
    assert_eq!(c.statuses(), ["ok", "ok", "never"], "the step before was Third's own generation");
}

/// #6837: each refusal is named, the clean operations are regenerated all
/// the same, and one undo gives back the statuses from before the call.
#[test]
fn generate_all_names_each_refusal_and_one_undo_restores() {
    let mut c = narrow_stock();
    for (wide, face) in [("Wide1", "After1"), ("Wide2", "After2")] {
        add_wide_pocket(&mut c, wide);
        c.ok("add_operation", json!({ "kind": "Face", "name": face, "tool": "EM-0400-2FL" }));
    }
    let _ = c.call("generate", json!({}));
    let before = c.statuses();
    assert_eq!((before[1].as_str(), before[3].as_str()), ("ok", "ok"), "{before:?}");
    let text = error_text(&c.call("generate", json!({ "all": true })));
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("generate: Wide1 - "), "{text}");
    assert!(lines.iter().any(|l| l.starts_with("Wide2 - ")), "{text}");
    assert_eq!(lines.last().copied(), Some("generated: After1, After2"), "{text}");
    c.ok("undo", json!({}));
    assert_eq!(c.statuses(), before, "one undo restores the statuses from before the call");
}

/// #6837: `all` and `name` together are refused by name and change
/// nothing; `all: false` is the unnamed generate.
#[test]
fn generate_refuses_name_with_all() {
    let mut c = three_faces();
    let text = error_text(&c.call("generate", json!({ "name": "First", "all": true })));
    assert!(text.contains("name") && text.contains("all"), "{text}");
    assert_eq!(c.statuses(), ["ok", "ok", "ok"]);
    c.ok("undo", json!({}));
    assert_eq!(c.statuses(), ["ok", "ok", "never"], "the refused call made no undo step");
    c.ok("redo", json!({}));
    // Every operation is current, so the unnamed generate has nothing to do.
    let generated = c.ok("generate", json!({ "all": false }));
    assert_eq!(keys(&generated), Vec::<String>::new(), "all: false is generate {{}}: {generated}");
    // After an edit, `all: false` regenerates only what is not current. The
    // edit is on Third, the last operation: an edit to First also makes the
    // operations after it stale (#2439), so generate {} answers all three then.
    c.ok("edit_operation", json!({ "name": "Third", "params": { "stepover": 2.0 } }));
    let generated = c.ok("generate", json!({ "all": false }));
    assert_eq!(keys(&generated), ["Third"], "all: false is generate {{}}: {generated}");
}
