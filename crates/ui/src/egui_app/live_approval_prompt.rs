//! The approval request of a live call (#7033): a modal over the shell while
//! `state.live_approval` holds a request from `camcraft-cli --ui` or an MCP
//! client. It names the operation, the exact path and the document, and the
//! operator clicks Approve or Refuse. Approve covers that one call, once;
//! Refuse and Escape write nothing. Enter answers nothing: a decision prompt
//! has no default answer (#6176). Drawn by the kit `Confirm` (`kit_prompt`).
//!
//! Provenance: our own layout over the kit's `Confirm`, after the overwrite
//! prompt (#3608). No HSMWorks material.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};
use std::time::Instant;

use crate::state::State;

pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(request) = state.live_approval.pending() else {
        return;
    };
    let lines = request.lines();
    let title = format!("Approve {}?", request.tool());
    let labels = super::kit_prompt::Labels { ok: "Approve", left: None, cancel: "Refuse" };
    let keys = super::kit_prompt::takes_keys(state, super::kit_prompt::Prompt::LiveApproval);
    let answer = super::kit_prompt::ask(ctx, Id::unique("live-approval-prompt"), ("status_warning", &title, Tone::Warning), &labels, keys, |ui| {
        super::kit_prompt::message(ui, "A program outside this window asks to run one call. Check each line.");
        for line in &lines {
            super::kit_prompt::message(ui, line);
        }
        super::kit_prompt::message(ui, "Approve lets that one call run once. Refuse writes nothing.");
    });
    match answer {
        Some(Action::Ok) => state.live_approval.approve(Instant::now()),
        Some(_) => state.live_approval.refuse(Instant::now()),
        None => {}
    }
}
