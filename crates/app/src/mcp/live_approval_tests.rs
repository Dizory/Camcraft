//! #7033: the approval request of a live call, state by state. Each arm
//! asserts the value the caller or the window sees, and that nothing runs
//! without the operator's click.

use super::*;
use crate::commands::History;
use crate::mcp::{answer_live_with, LiveGate, LiveOptions};
use crate::world::new_world;

fn line(id: u64, tool: &str, args: &Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": tool, "arguments": args } })
        .to_string()
}

fn text(verdict: Verdict) -> String {
    let Verdict::Answer(Some(reply)) = verdict else { panic!("expected an answer, got {verdict:?}") };
    let reply: Value = serde_json::from_str(&reply).expect("json");
    assert_eq!(reply["result"]["isError"], json!(true), "{reply}");
    reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned()
}

fn save(path: &str) -> Value {
    json!({ "path": path })
}

#[test]
fn a_gated_call_opens_one_request_and_tells_the_caller_what_to_do() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let said = text(a.gate(&line(1, "save_project", &save("/tmp/a.camproj")), None, now));
    assert!(said.contains("approval pending"), "{said}");
    assert!(said.contains("/tmp/a.camproj"), "{said}");
    assert!(said.contains("Nothing was written"), "{said}");
    assert!(said.contains("send this same call again"), "{said}");
    let request = a.pending().expect("the window has a request");
    assert_eq!(request.tool(), "save_project");
    assert_eq!(request.target(), Some("/tmp/a.camproj"));
    let lines = request.lines();
    assert_eq!(lines[0], "Operation: save_project");
    assert_eq!(lines[1], "Path: /tmp/a.camproj");
    assert_eq!(lines[2], "Document: not saved yet");
    assert!(lines[3].starts_with("Arguments: {\"path\":\"/tmp/a.camproj\"}"), "{lines:?}");
}

#[test]
fn the_caller_cannot_approve_its_own_request() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save("/tmp/a.camproj"));
    for n in 0..5 {
        let said = text(a.gate(&call, None, now + Duration::from_secs(n)));
        assert!(said.contains("approval pending"), "repeat {n}: {said}");
    }
    assert!(a.pending().is_some(), "the request still waits for the window");
}

#[test]
fn an_approval_covers_one_call_with_the_same_arguments_once() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save("/tmp/a.camproj"));
    text(a.gate(&call, None, now));
    a.approve(now);
    assert!(a.pending().is_none());
    // A changed path is a new request, not a run.
    let other = text(a.gate(&line(2, "save_project", &save("/tmp/b.camproj")), None, now));
    assert!(other.contains("/tmp/b.camproj") && other.contains("approval pending"), "{other}");
    assert_eq!(a.pending().and_then(ApprovalRequest::target), Some("/tmp/b.camproj"));
    // The approved call still runs, with exactly its approval.
    let Verdict::Run(Some(approved)) = a.gate(&call, None, now) else { panic!("approved call must run") };
    let gate = LiveGate { approved: Some(approved), auto_approve_non_critical: false };
    assert!(gate.check("save_project", &save("/tmp/a.camproj")).is_ok());
    assert!(gate.check("save_project", &save("/tmp/b.camproj")).is_err());
    // Replay: the same call again asks again.
    let replay = text(a.gate(&call, None, now));
    assert!(replay.contains("approval pending"), "{replay}");
}

#[test]
fn a_refused_request_writes_nothing_and_is_told_once() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save("/tmp/a.camproj"));
    text(a.gate(&call, None, now));
    a.refuse(now);
    let said = text(a.gate(&call, None, now));
    assert!(said.contains("the operator refused this request"), "{said}");
    assert!(said.contains("Nothing was written"), "{said}");
    assert!(a.pending().is_none(), "a refusal opens no new request");
    let again = text(a.gate(&call, None, now));
    assert!(again.contains("approval pending"), "asking again is allowed: {again}");
}

#[test]
fn an_expired_request_or_approval_runs_nothing() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save("/tmp/a.camproj"));
    text(a.gate(&call, None, now));
    a.approve(now);
    let late = now + LIFETIME + Duration::from_secs(1);
    let said = text(a.gate(&call, None, late));
    assert!(said.contains("approval pending"), "an old approval is gone: {said}");
    // A request nobody answered ends too; the next call opens a new one.
    a.expire(None, late + LIFETIME + Duration::from_secs(1));
    assert!(a.pending().is_none());
}

#[test]
fn an_approval_is_for_the_document_that_asked() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "save_project", &save("/tmp/a.camproj"));
    let doc_a = Path::new("/tmp/one.camproj");
    text(a.gate(&call, Some(doc_a), now));
    a.approve(now);
    let said = text(a.gate(&call, Some(Path::new("/tmp/two.camproj")), now));
    assert!(said.contains("approval pending"), "{said}");
    let shown = a.pending().map(ApprovalRequest::lines).unwrap_or_default();
    assert_eq!(shown[2], "Document: /tmp/two.camproj");
}

#[test]
fn calls_that_need_no_approval_and_the_live_refusals_pass_through() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    assert!(matches!(a.gate(&line(1, "list_tools", &json!({})), None, now), Verdict::Run(None)));
    assert!(matches!(a.gate("{\"jsonrpc\":\"2.0\",\"method\":\"ping\",\"id\":2}", None, now), Verdict::Run(None)));
    assert!(matches!(a.gate("not json", None, now), Verdict::Run(None)));
    // open_project keeps its own refusal (the live session answers it).
    assert!(matches!(a.gate(&line(3, "open_project", &save("/tmp/a.camproj")), None, now), Verdict::Run(None)));
    assert!(a.pending().is_none());
}

#[test]
fn a_post_asks_the_same_way_and_runs_only_after_the_click() {
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let call = line(1, "post", &json!({ "output": "/tmp/job.nc" }));
    let said = text(a.gate(&call, None, now));
    assert!(said.contains("post: approval pending") && said.contains("/tmp/job.nc"), "{said}");
    a.approve(now);
    assert!(matches!(a.gate(&call, None, now), Verdict::Run(Some(_))));
}

#[test]
fn only_the_approved_call_writes_its_file() {
    let dir = std::env::temp_dir().join(format!("camcraft-7033-app-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let (one, two) = (dir.join("one.camproj"), dir.join("two.camproj"));
    let world = new_world();
    let mut history = History::default();
    let mut a = LiveApproval::default();
    let now = Instant::now();
    let run = |a: &mut LiveApproval, history: &mut History, id: u64, path: &Path| {
        let wire = line(id, "save_project", &save(&path.display().to_string()));
        let approved = match a.gate(&wire, None, now) {
            Verdict::Run(approved) => approved,
            Verdict::Answer(_) => return false,
        };
        let options = LiveOptions { gate: LiveGate { approved, auto_approve_non_critical: false }, ..LiveOptions::default() };
        answer_live_with(&world, history, None, &wire, &options);
        true
    };
    assert!(!run(&mut a, &mut history, 1, &one));
    assert!(!one.exists(), "nothing is written before the click");
    a.approve(now);
    assert!(!run(&mut a, &mut history, 2, &two), "a different path is a new request");
    assert!(!two.exists());
    a.approve(now);
    assert!(run(&mut a, &mut history, 3, &two), "the approved path runs");
    assert!(two.exists() && !one.exists(), "only the approved path was written");
    let _ = std::fs::remove_dir_all(&dir);
}
