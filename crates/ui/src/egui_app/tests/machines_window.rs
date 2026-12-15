//! #6570: machine selection and setup are in the Machines window, not in
//! Properties. Pins: each door opens the window for its setup; the window
//! holds the setup's machine controls and the catalogue; Properties holds
//! no machine control. Provenance: our own window law.

use super::*;
use crate::egui_app::machines_window::{IN_WINDOW, TITLE};
use crate::state::SetupPage;

type H = Harness<'static, ShellUi>;

fn with_setup() -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    h
}

#[test]
fn the_window_is_closed_on_a_fresh_state() {
    let mut h = with_setup();
    h.run_steps(2);
    assert!(h.state().state.machines_pane.window.is_none());
    assert!(h.query_by_label("Use for this setup").is_none());
}

#[test]
fn the_setup_machine_node_opens_the_window_and_keeps_the_properties_subject() {
    let mut h = with_setup();
    let before = h.state().state.ui_target.clone();
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    h.run_steps(3);
    assert_eq!(h.state().state.machines_pane.window.as_deref(), Some("Setup1"));
    assert_eq!(h.state().state.ui_target, before, "Properties keeps its subject");
    assert!(h.query_by_label("This setup has its own machine").is_some(), "the setup's machine page is in the window");
    assert!(h.query_by_label("Machine library").is_some());
    assert!(h.query_all_by_label("Refresh").count() >= 1);
}

#[test]
fn properties_shows_no_machine_control_for_the_machine_page() {
    let mut h = with_setup();
    h.state_mut().state.ui_target = UiTarget::SetupNode("Setup1".into(), SetupPage::Machine);
    h.run_steps(3);
    assert!(h.query_by_label(IN_WINDOW).is_some());
    for control in ["Machine library", "Load other", "Load machine (.mch)", "Choose machine", "Use for this setup"] {
        assert!(h.query_by_label(control).is_none(), "{control:?} is not in Properties");
    }
}

#[test]
fn the_window_close_drops_it_and_queues_nothing() {
    let mut h = with_setup();
    h.state_mut().state.open_machines_window("Setup1");
    h.run_steps(3);
    let queued = h.state().state.pending.len();
    h.get_by_label("Close").click();
    h.run_steps(3);
    assert!(h.state().state.machines_pane.window.is_none());
    assert_eq!(h.state().state.pending.len(), queued);
    let _ = TITLE;
}
