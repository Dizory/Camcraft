//! #6300 (UI audit #6292, group B): an operation page whose draft the door
//! will refuse on Apply shows a state word ("Apply will be refused - see
//! Issues") on the page and on the Apply hover; the reason is a row of the
//! Issues card. A draft with no refusal, and an unchanged draft, add no row.
//! Provenance: our own tests over our own UI; no HSMWorks material.
//!
//! Gate map: covers ui::egui_app::issues_card (apply_reasons) and
//! ui::egui_app::op_page (actions).

use crate::egui_app::dialog_tests::{face, opened, page};
use crate::egui_app::issues_card::rows::{Fix, Level, collect};
use camcraft_app::operation::OpParams;
use egui_kittest::kittest::Queryable;

#[test]
fn a_refused_draft_shows_the_word_and_the_reason_is_an_issues_row() {
    let mut st = opened(face());
    let name = st.op_ui.name.clone();
    // Unchanged: no row.
    assert!(collect(&st).iter().all(|r| !r.cause.contains("Apply will be refused")), "{:?}", collect(&st));
    // A usable edit: no row.
    if let OpParams::Face { stepover, .. } = &mut st.op_ui.params {
        *stepover = 2.0;
    }
    assert!(collect(&st).iter().all(|r| !r.cause.contains("Apply will be refused")));
    // A value that the door refuses.
    if let OpParams::Face { plunge_feed, .. } = &mut st.op_ui.params {
        *plunge_feed = -5.0;
    }
    let rows = collect(&st);
    let row = rows.iter().find(|r| r.cause.contains("Apply will be refused")).unwrap_or_else(|| panic!("{rows:?}"));
    assert!(row.cause.contains("plunge feed"), "the row names the field: {}", row.cause);
    assert_eq!((row.level, &row.fix), (Level::Failed, &Fix::Open(name)));
    let reason = crate::feedback::apply_refusal(None, &st.op_ui.params).expect("a reason");

    let mut h = page(st);
    h.run();
    assert!(h.query_by_label(crate::feedback::APPLY_REFUSED).is_some(), "the page shows the state word");
    assert!(h.query_by_label_contains("plunge feed").is_none(), "the reason is not on the page");
    assert!(h.query_by_label(&format!("Apply will be refused: {reason}")).is_none());
}
