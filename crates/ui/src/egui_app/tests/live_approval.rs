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

#[test]
fn the_window_shows_the_exact_path_with_approve_and_refuse() {
    let path = target("shown");
    let mut rig = Rig::new();
    assert!(rig.harness.query_by_label("Approve").is_none(), "no request, no prompt");
    rig.call("save_project", &json!({ "path": path }));
    let h = &rig.harness;
    h.get_by_label("Approve");
    h.get_by_label("Refuse");
    h.get_by_label("Operation: save_project");
    h.get_by_label(&format!("Path: {}", path.display()));
    h.get_by_label("Document: not saved yet");
    let st = &h.state().state;
    assert_eq!(st.live_approval.pending().and_then(|r| r.target()), Some(path.to_str().unwrap_or_default()));
    assert_eq!(st.status, "agent: a call waits for your approval");
    assert!(!path.exists());
}

#[test]
fn the_click_approves_one_repeat_of_that_call_and_the_caller_cannot_click() {
    let path = target("approved");
    let _ = std::fs::remove_file(&path);
    let args = json!({ "path": path });
    let mut rig = Rig::new();
    for _ in 0..3 {
        let text = rig.call("save_project", &args);
        assert!(text.contains("approval pending"), "{text}");
        assert!(!path.exists(), "repeating the call is not an approval");
    }
    rig.harness.get_by_label("Approve").click();
    rig.harness.run();
    assert!(rig.harness.query_by_label("Approve").is_none(), "the prompt is answered");
    assert!(!path.exists(), "the click alone writes nothing: the caller repeats the call");
    let rx = rig.send("save_project", &args);
    rig.harness.run();
    let reply: Value = serde_json::from_str(&rx.try_recv().expect("answer").expect("line")).expect("json");
    assert_eq!(reply["result"]["isError"], json!(false), "{reply}");
    assert!(path.exists(), "the approved call wrote the exact path");
    // A replay of the same call asks again and writes nothing new.
    let _ = std::fs::remove_file(&path);
    let text = rig.call("save_project", &args);
    assert!(text.contains("approval pending"), "{text}");
    assert!(!path.exists(), "an approval covers one call");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn an_approval_does_not_cover_another_path() {
    let (one, two) = (target("cover-one"), target("cover-two"));
    let mut rig = Rig::new();
    rig.call("save_project", &json!({ "path": one }));
    rig.harness.get_by_label("Approve").click();
    rig.harness.run();
    let text = rig.call("save_project", &json!({ "path": two }));
    assert!(text.contains("approval pending") && text.contains(&two.display().to_string()), "{text}");
    assert!(!one.exists() && !two.exists(), "neither path was written");
    rig.harness.get_by_label(&format!("Path: {}", two.display()));
}

#[test]
fn refuse_and_escape_write_nothing_and_the_caller_is_told() {
    for escape in [false, true] {
        let path = target(if escape { "escape" } else { "refuse" });
        let args = json!({ "path": path });
        let mut rig = Rig::new();
        rig.call("save_project", &args);
        if escape {
            rig.harness.key_press(egui::Key::Escape);
        } else {
            rig.harness.get_by_label("Refuse").click();
        }
        rig.harness.run();
        assert!(rig.harness.query_by_label("Approve").is_none(), "the prompt is answered");
        let text = rig.call("save_project", &args);
        assert!(text.contains("the operator refused this request"), "escape={escape}: {text}");
        assert!(!path.exists(), "escape={escape}: a refusal writes nothing");
    }
}

#[test]
fn an_approved_call_still_meets_the_tools_own_refusals() {
    let path = std::env::temp_dir().join(format!("camcraft-7033-{}-missing-dir", std::process::id())).join("x.camproj");
    let args = json!({ "path": path });
    let mut rig = Rig::new();
    rig.call("save_project", &args);
    rig.harness.get_by_label("Approve").click();
    rig.harness.run();
    let text = rig.call("save_project", &args);
    assert!(!text.contains("approval pending"), "the approval was used: {text}");
    assert!(!text.is_empty() && !path.exists(), "the save refused by name and wrote nothing: {text}");
}

#[test]
fn a_post_asks_in_the_window_too() {
    let out = target("post").with_extension("nc");
    let mut rig = Rig::new();
    let text = rig.call("post", &json!({ "output": out }));
    assert!(text.contains("post: approval pending"), "{text}");
    rig.harness.get_by_label("Operation: post");
    rig.harness.get_by_label(&format!("Path: {}", out.display()));
    assert!(!out.exists());
}
