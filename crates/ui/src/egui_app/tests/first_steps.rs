//! #7017: the Browser footer and the Properties pane give the same first
//! setup steps, in the same order, from one source list; Properties also
//! opens the machine choice.
//! Gate map: covers ui::egui_app::first_steps, browser_pane (the footer)
//! and op_page::no_operation_page.
//! Provenance: our own tests; no HSMWorks material involved.

use super::pane_fold::harness as blank;
use super::*;
use crate::egui_app::first_steps::{self, HEADING, STEPS, THEN};
use crate::state::SetupPage;

#[test]
fn the_steps_are_the_four_setup_controls_in_order() {
    let names: Vec<&str> = STEPS.iter().map(|s| s.name).collect();
    assert_eq!(names, ["Machine", "Stock", "Origin (WCS)", "Tools"]);
    assert_eq!(first_steps::lines()[0], "1. Machine (Browser, Machine row)");
    assert_eq!(first_steps::lines()[2], "3. Origin (WCS) (Setup ribbon, Origin)");
    assert!(STEPS.iter().all(|s| !s.control.is_empty()), "each step names its control");
}

#[test]
fn browser_and_properties_each_draw_every_step_and_the_heading() {
    let h = blank();
    for line in first_steps::lines() {
        assert_eq!(h.query_all_by_label(line.as_str()).count(), 2, "Browser and Properties both draw {line}");
    }
    assert_eq!(h.query_all_by_label(HEADING).count(), 2, "both panes draw the heading");
    assert_eq!(h.query_all_by_label(THEN).count(), 2, "both panes draw the closing line");
}

#[test]
fn a_new_document_has_no_machine_and_the_guide_opens_the_machine_choice() {
    let mut h = blank();
    let (rows, _) = panes::browser_rows(&h.state().state);
    let machine = rows.iter().find(|r| r.label == "Machine").expect("Machine row");
    assert_eq!(machine.state.as_ref().map(|s| s.word), Some("not set"));
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Choose machine").click();
    h.run_steps(3);
    assert!(
        matches!(h.state().state.ui_target, UiTarget::SetupNode(_, SetupPage::Machine)),
        "the guide opens the machine page (target {:?})",
        h.state().state.ui_target
    );
}
