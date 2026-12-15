//! Multi-document behavior in the application bar.

use egui::accesskit::Role;

use super::*;

fn create_setup(h: &mut Harness<'static, ShellUi>) {
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup {
        name: None,
        datum_from: None,
    });
    h.run();
}

/// Two tabs keep separate documents and a click activates the parked one.
#[test]
fn the_tab_strip_switches_between_open_documents() {
    let mut h = shell_harness();
    h.run_steps(3);
    h.state_mut().state.project_path = Some(std::path::PathBuf::from("first.camproj"));
    create_setup(&mut h);
    let first = h.state().state.document_id();
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(4);
    assert_eq!(h.state().state.document_count(), 2);
    assert_ne!(h.state().state.document_id(), first);
    h.get_by_role_and_label(Role::Tab, "first.camproj •").click();
    h.run_steps(3);
    assert_eq!(
        h.state().state.document_id(),
        first,
        "the first tab activates its parked document"
    );
    assert_eq!(
        h.state().state.project_path.as_deref(),
        Some(std::path::Path::new("first.camproj"))
    );
}

/// The plus is a Start-page control. It does not create an empty tab until
/// the user chooses New or Open there.
#[test]
fn the_tab_plus_opens_home_without_creating_a_document() {
    let mut h = shell_harness();
    h.run_steps(3);
    let count = h.state().state.document_count();
    let name = panes::document_name(&h.state().state);
    let tab = h
        .get_by_role_and_label(Role::Tab, &name)
        .rect();
    let plus = h.get_by_role_and_label(Role::Button, panes::NEW_TAB).rect();
    assert!(
        plus.left() - tab.right() < 8.0,
        "the new-document plus follows the last document tab: tab {tab:?}, plus {plus:?}"
    );
    h.get_by_role_and_label(Role::Button, panes::NEW_TAB).click();
    h.run_steps(2);
    assert_eq!(h.state().state.document_count(), count);
    assert!(super::super::home::is_open(&mut h.state_mut().state));
}

/// The active tab remains visible when the other tabs overflow.
#[test]
fn the_tab_strip_moves_hidden_documents_to_its_own_menu() {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(900.0, 768.0));
    h.run_steps(3);
    for index in 0..4 {
        h.state_mut().state.project_path =
            Some(std::path::PathBuf::from(format!("document-{index}.camproj")));
        create_setup(&mut h);
        h.state_mut().state.pending.push_back(CommandKind::NewDocument);
        h.run_steps(3);
    }
    assert!(h.state().state.document_count() >= 4);
    let active = panes::document_name(&h.state().state);
    assert!(
        h.query_by_role_and_label(Role::Tab, &active).is_some(),
        "the active tab remains in the strip"
    );
    assert!(
        h.query_by_role_and_label(Role::Button, panes::MORE_TABS).is_some(),
        "hidden tabs have their own overflow menu"
    );
    h.get_by_role_and_label(Role::Button, panes::MORE_TABS).click();
    h.run_steps(2);
    assert!(
        h.query_by_role_and_label(Role::Button, "document-0.camproj •").is_some(),
        "the overflow menu names a hidden document"
    );
    let first = h
        .state()
        .state
        .document_summaries()
        .into_iter()
        .find(|document| document.name == "document-0.camproj")
        .map(|document| document.id)
        .unwrap_or_else(|| panic!("the first parked document is summarized"));
    h.get_by_role_and_label(Role::Button, "document-0.camproj •").click();
    h.run_steps(3);
    assert_eq!(
        h.state().state.document_id(),
        first,
        "an overflow pick activates its hidden tab"
    );
}
