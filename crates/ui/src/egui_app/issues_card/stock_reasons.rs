//! The Issues rows of a setup whose "What <previous setup> leaves behind"
//! stock cannot be carried (#6300, UI audit #6292, group B). The setup
//! page shows a state word and "see Issues"; the reason and what to do
//! are here. Derived at read time from the world.
//! Provenance: our own code; no HSMWorks material involved.

use super::rows::{Fix, IssueRow, Level};
use crate::state::{SetupPage, State, UiTarget};
use camcraft_app::setup_stock::{self, StockSource};

/// A setup that takes the carried stock and cannot get it blocks the stock
/// simulation (Failed). A setup with its own stock gets a Note, but only
/// while its Settings page is open.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let w = &state.world;
    let mut out = Vec::new();
    for name in camcraft_app::setup::names(w) {
        let (Some(prev), Some(why)) = (setup_stock::previous(w, &name), setup_stock::carry_refusal(w, &name)) else { continue };
        let fix = || Fix::ShowStockSource(name.clone());
        if setup_stock::effective(w, &name) == Some(StockSource::FromPrevious) {
            let cause = format!(
                "{name}: the stock simulation cannot use what {prev} leaves behind: {why}. To go on, choose \"Its own stock\" \
                 for this setup, or hold the part here the way {prev} holds it (flipped over X or Y, or turned about Z, also works)."
            );
            out.push(IssueRow { level: Level::Failed, cause, fix: fix(), op: None });
        } else if matches!(state.pane_target(), UiTarget::SetupNode(n, SetupPage::Settings) if *n == name) {
            let cause = format!("{name}: cannot take what {prev} leaves behind: {why}.");
            out.push(IssueRow { level: Level::Note, cause, fix: fix(), op: None });
        }
    }
    out
}
