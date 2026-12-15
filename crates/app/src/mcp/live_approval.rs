//! The approval request of a live call that the gate refuses (#7033): a
//! caller outside the window (`camcraft-cli --ui`, an MCP client) asks for a
//! file write or another gated step, the window shows one request with the
//! exact tool and arguments, and the operator approves or refuses it there.
//! The caller is told what is open and repeats the same call afterwards.
//!
//! The law, pinned by tests: only [`LiveApproval::approve`] (the window's
//! button) grants; an approval covers one call with the same tool and the
//! same arguments, once, for one document, for [`LIFETIME`]; a refused,
//! expired, replayed or changed call runs nothing.
//!
//! Provenance: our own state machine over the gate of `live.rs` (#1942).
//! Clean-room, public sources only.

use super::live::{is_live_refused, requires_approval, ApprovedCall};
use super::tool_err;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long a request, or the approval of one, stays valid.
pub const LIFETIME: Duration = Duration::from_secs(300);

/// Arguments longer than this are cut in the window's text.
const SHOWN_ARGS: usize = 400;

/// One call that waits for, or got, the operator's answer.
#[derive(Clone, Debug)]
pub struct ApprovalRequest {
    tool: String,
    arguments: Value,
    document: Option<PathBuf>,
    asked: Instant,
}

impl ApprovalRequest {
    fn same_call(&self, tool: &str, args: &Value) -> bool {
        self.tool == tool && self.arguments == *args
    }

    /// The tool the caller asks to run.
    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }

    /// The exact path, output or library argument, when the call has one.
    #[must_use]
    pub fn target(&self) -> Option<&str> {
        ["path", "output", "library"].iter().find_map(|k| self.arguments.get(*k)?.as_str())
    }

    /// The lines the window shows: operation, exact path, document, arguments.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!("Operation: {}", self.tool)];
        if let Some(target) = self.target() {
            lines.push(format!("Path: {target}"));
        }
        lines.push(match &self.document {
            Some(doc) => format!("Document: {}", doc.display()),
            None => "Document: not saved yet".to_owned(),
        });
        let mut args = self.arguments.to_string();
        if args.chars().count() > SHOWN_ARGS {
            args = args.chars().take(SHOWN_ARGS).collect::<String>() + "...";
        }
        lines.push(format!("Arguments: {args}"));
        lines
    }
}

/// What the window does with one wire line.
#[derive(Debug)]
pub enum Verdict {
    /// Run the line; the approval, if any, is the one the operator gave.
    Run(Option<ApprovedCall>),
    /// Answer the line now with this reply; nothing runs.
    Answer(Option<String>),
}

/// The pending request, the operator's grant and refusal of one call.
#[derive(Debug, Default)]
pub struct LiveApproval {
    pending: Option<ApprovalRequest>,
    granted: Option<ApprovalRequest>,
    refused: Option<ApprovalRequest>,
}

impl LiveApproval {
    /// The request that waits for the operator, if any.
    #[must_use]
    pub fn pending(&self) -> Option<&ApprovalRequest> {
        self.pending.as_ref()
    }

    /// The operator approves the pending request. It covers that one call.
    pub fn approve(&mut self, now: Instant) {
        if let Some(mut request) = self.pending.take() {
            request.asked = now;
            self.granted = Some(request);
        }
    }

    /// The operator refuses the pending request. Nothing runs.
    pub fn refuse(&mut self, now: Instant) {
        if let Some(mut request) = self.pending.take() {
            request.asked = now;
            self.refused = Some(request);
        }
    }

    /// Drop each request that is old, or that belongs to another document.
    pub fn expire(&mut self, document: Option<&Path>, now: Instant) {
        for slot in [&mut self.pending, &mut self.granted, &mut self.refused] {
            let stale = slot.as_ref().is_some_and(|r| {
                now.saturating_duration_since(r.asked) > LIFETIME || r.document.as_deref() != document
            });
            if stale {
                *slot = None;
            }
        }
    }

    /// Decide one wire line from a caller outside the window. A call that
    /// needs no approval runs as before; a gated call runs only with the
    /// operator's grant, and otherwise opens (or keeps) one request.
    pub fn gate(&mut self, line: &str, document: Option<&Path>, now: Instant) -> Verdict {
        let parsed: Option<Value> = serde_json::from_str(line.trim()).ok();
        let Some(msg) = parsed.as_ref().filter(|m| m.get("method").and_then(Value::as_str) == Some("tools/call"))
        else {
            return Verdict::Run(None);
        };
        let params = msg.get("params");
        let Some(tool) = params.and_then(|p| p.get("name")?.as_str()) else {
            return Verdict::Run(None);
        };
        let args = params
            .and_then(|p| p.get("arguments").cloned())
            .filter(|a| !a.is_null())
            .unwrap_or_else(|| json!({}));
        if is_live_refused(tool) || requires_approval(tool, &args).is_none() {
            return Verdict::Run(None);
        }
        self.expire(document, now);
        if self.granted.as_ref().is_some_and(|r| r.same_call(tool, &args)) {
            self.granted = None;
            return Verdict::Run(Some(ApprovedCall::new(tool, args)));
        }
        let text = if self.refused.as_ref().is_some_and(|r| r.same_call(tool, &args)) {
            self.refused = None;
            format!(
                "{tool}: the operator refused this request in the window. Nothing was written. \
                 Send the call again to ask again."
            )
        } else {
            if !self.pending.as_ref().is_some_and(|r| r.same_call(tool, &args)) {
                self.pending = Some(ApprovalRequest {
                    tool: tool.to_owned(),
                    arguments: args.clone(),
                    document: document.map(Path::to_path_buf),
                    asked: now,
                });
            }
            pending_text(tool, &args)
        };
        let reply = msg.get("id").map(|id| json!({ "jsonrpc": "2.0", "id": id, "result": tool_err(&text) }).to_string());
        Verdict::Answer(reply)
    }
}

fn pending_text(tool: &str, args: &Value) -> String {
    let target = ["path", "output", "library"]
        .iter()
        .find_map(|k| args.get(*k)?.as_str())
        .map_or_else(String::new, |t| format!(" for the path {t}"));
    format!(
        "{tool}: approval pending. The window asks the operator to approve this call{target}. \
         Nothing was written. After the operator answers in the window, send this same call again. \
         The request ends after {} minutes.",
        LIFETIME.as_secs() / 60
    )
}

#[cfg(test)]
#[path = "live_approval_tests.rs"]
mod tests;
