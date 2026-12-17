//! The Issues row of a draft that the door will refuse on Apply (#6300, UI
//! audit #6292 group B): the operation page shows "Apply will be refused -
//! see Issues"; the reason is here. Derived at read time from the open
//! draft. A reason that another derived row already states (the wire
//! compensation, the rest-pocket draft) is not repeated.
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::model;

use super::rows::{Fix, IssueRow, Level};
use crate::state::{State, UiTarget};

/// Add the row of the open operation page's draft refusal, if any.
pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    let UiTarget::Operation(n) = state.pane_target() else {
        return;
    };
    if *n != state.op_ui.name {
        return;
    }
    let live = model::find_by_name(&state.world, n).and_then(|e| model::operation_of(&state.world, &e));
    if live.as_ref().is_some_and(|o| o.params == state.op_ui.params && o.area == state.op_ui.area) {
        return;
    }
    let Some(why) = crate::feedback::apply_refusal(live.as_ref().map(|o| &o.params), &state.op_ui.params) else {
        return;
    };
    let core = why.trim_end_matches('.');
    if out.iter().any(|r| r.cause.contains(core)) {
        return;
    }
    out.push(IssueRow { level: Level::Failed, cause: format!("{n}: Apply will be refused: {why}"), fix: Fix::Open(n.clone()), op: Some(n.clone()) });
}
