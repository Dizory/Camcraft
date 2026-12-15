//! #7033: a live `save_project` from the CLI that the gate refuses meets
//! an approval request in the window. The caller is told what to do; only
//! the operator's click in the window approves it.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;
use camcraft_app::mcp::{Inbox, Request};
use serde_json::{json, Value};
use std::sync::mpsc::{Receiver, Sender};

struct Rig {
    harness: Harness<'static, ShellUi>,
    tx: Sender<Request>,
    next_id: u64,
}

impl Rig {
    fn new() -> Self {
        let mut harness = Harness::builder()
            .with_size(Vec2::new(1280.0, 720.0))
            .build_ui_state(frame, ShellUi::blank());
        let (tx, inbox) = Inbox::channel();
        harness.state_mut().state.ui_link = Some(inbox);
        Self { harness, tx, next_id: 1 }
    }

    fn send(&mut self, tool: &str, args: &Value) -> Receiver<Option<String>> {
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": tool, "arguments": args } })
        .to_string();
        let (request, rx) = Request::pair(line);
        self.tx.send(request).expect("the window's inbox is open");
        rx
    }

    /// One call and the window's answer text (the tool's own text).
    fn call(&mut self, tool: &str, args: &Value) -> String {
        let rx = self.send(tool, args);
        self.harness.run();
        let reply = rx.try_recv().expect("the window answered").expect("a reply line");
        let reply: Value = serde_json::from_str(&reply).expect("json");
        reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned()
    }
}

fn target(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("camcraft-7033-{}-{name}.camproj", std::process::id()))
}

#[test]
fn a_refused_live_save_tells_the_caller_that_approval_is_pending_in_the_window() {
    let path = target("pending");
    let _ = std::fs::remove_file(&path);
    let mut rig = Rig::new();
    let text = rig.call("save_project", &json!({ "path": path }));
    assert!(text.contains("approval pending"), "the caller learns what is open: {text}");
    assert!(text.contains(&path.display().to_string()), "the answer names the exact path: {text}");
    assert!(text.contains("Nothing was written"), "{text}");
    assert!(!path.exists(), "nothing is written before the operator answers");
}
