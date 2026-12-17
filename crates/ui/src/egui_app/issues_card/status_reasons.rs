//! The Issues rows of failed actions (#6300 slice A, UI audit #6292 group
//! A): open, save, export, import, drop, panel setup, ribbon, MCP, CLI link
//! and the warning of a post that wrote its file. The status line shows
//! only a state word; the reason is one row for each area, read at draw time
//! from `State::issues_view.reasons`. The row has a Dismiss fix.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;
use crate::status_reasons::ReasonId;

/// The rows of the failed actions that stand, in the order of the areas.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let mut out: Vec<IssueRow> = state
        .issues_view.reasons
        .iter()
        .map(|(id, reason)| {
            let reason = reason.trim_end_matches('.');
            let (level, cause) = match id {
                ReasonId::Area("Post warning") => (Level::Review, format!("Post wrote its file with a warning: {reason}.")),
                ReasonId::Area(area) => (Level::Failed, format!("{area}: {reason}.")),
                ReasonId::DefaultMachine(_) => (Level::Failed, format!("{reason}.")),
            };
            IssueRow { level, cause, fix: Fix::Dismiss(id), op: None }
        })
        .collect();
    // #6300 slice B3: the open EDM operation page's refusals.
    out.extend(super::edm_reasons::rows(state));
    out
}
