//! #7699: the source filter that the Library page of the Machines window
//! starts on - "Mine" when the user has a machine file of their own, "All"
//! when they have none - and the machine that a setup uses, which no filter
//! hides.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::machines_window and ui::egui_app::machines_pane.

use super::*;
use camcraft_app::machine::library::MachineEntry;
use crate::egui_app::machines_window::rows::{ALL, MINE, NAME, STATE};

/// A machine file of `model`, as a shop's own file reads.
fn mill(model: &str) -> String {
    format!(
        r#"{{ "general": {{ "model": "{model}", "kind": "mill" }}, "kinematics": {{ "default": {{ "units": {{ "length": "mm" }}, "parts": [
        {{ "name": "X", "type": "linear" }}, {{ "name": "Y", "type": "linear" }}, {{ "name": "Z", "type": "linear" }} ] }} }} }}"#
    )
}

/// The names of the rows that the page draws now, group by group.
fn drawn(h: &H) -> Vec<String> {
    let view = h.state().state.machines_pane.rows.view();
    view.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.cells[NAME].clone())).collect()
}

/// The place of the shipped machine `name` in the catalogue.
fn shipped_at(h: &H, name: &str) -> usize {
    let list = h.state().state.machines_pane.list.as_ref().expect("the catalogue was read");
    list.iter().position(|e| e.name == name && matches!(e.source, MachineSource::Builtin(_))).unwrap_or_else(|| panic!("{name} is shipped"))
}

/// The state word of the row at `index`, as the page draws it (`None`: no row).
fn state_at(h: &H, index: usize) -> Option<String> {
    h.state().state.machines_pane.rows.view().row(index).map(|(_, r)| r.cells[STATE].clone())
}

/// A shop with a machine file of its own: the page opens on "Mine", shows
/// that machine, and leaves out a shipped machine that no setup uses.
#[test]
fn the_page_opens_on_the_users_own_machines() {
    let dir = user_dir("library_start_mine");
    std::fs::write(dir.join("shop.mch"), mill("SHOP M")).expect("write the machine file");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    let p = &h.state().state.machines_pane;
    assert_eq!(p.browse.source, MINE, "the page opens on Mine");
    let list = p.list.as_ref().expect("the catalogue was read");
    let used = &p.used.mounted;
    let shown: Vec<&MachineEntry> = p.rows.view().groups.iter().flat_map(|g| g.rows.iter()).map(|r| &list[r.index]).collect();
    let kept: Vec<&str> = shown.iter().map(|e| e.name.as_str()).collect();
    assert!(kept.contains(&"SHOP M"), "the user's own machine shows: {kept:?}");
    assert!(shown.len() < list.len(), "the filter leaves the shipped machines out: {kept:?}");
    let foreign: Vec<&str> = shown.iter().filter(|e| matches!(e.source, MachineSource::Builtin(_)) && e.source.mount_path() != *used).map(|e| e.name.as_str()).collect();
    assert!(foreign.is_empty(), "no shipped machine but the one in use: {foreign:?}");
    let count = p.rows.view().count.clone();
    assert!(count.starts_with(&format!("{} of {} machines", shown.len(), list.len())), "the line says a source filter is on: {count}");
    click_machine(&mut h, "SHOP M");
    assert_eq!(selected(&h).as_deref(), Some("SHOP M"), "the page acts on the machine it shows");
    let _ = std::fs::remove_dir_all(&dir);
}

/// No machine file of the user's own: the page opens on "All", so it is not
/// an empty page, and every machine of the catalogue has its row.
#[test]
fn the_page_opens_on_all_without_a_machine_file_of_the_user() {
    let mut h = library_at(Vec2::new(1280.0, 720.0), None);
    assert_eq!(h.state().state.machines_pane.browse.source, ALL, "no machine of the user's own: every machine");
    let names = drawn(&h);
    let list = h.state().state.machines_pane.list.as_ref().expect("the catalogue was read");
    assert_eq!(names.len(), list.len(), "every machine shows: {names:?}");
    let count = h.state().state.machines_pane.rows.view().count.clone();
    assert!(count.starts_with(&format!("{} machines", list.len())), "the line says no filter is on: {count}");
    click_machine(&mut h, "Haas DM-1");
    assert_eq!(selected(&h).as_deref(), Some("Haas DM-1"));
}

/// The setup uses a shipped machine and the user has a machine file too: the
/// page opens on "Mine", and the machine in use keeps its row, its state word
/// and the selection, so a filter never loses the setup's machine.
#[test]
fn a_shipped_machine_in_use_keeps_its_row_under_mine() {
    let dir = user_dir("library_start_shipped");
    std::fs::write(dir.join("shop.mch"), mill("SHOP M")).expect("write the machine file");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    close_window(&mut h);
    h.state_mut().state.machines_pane.selected = None;
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    h.run_steps(3);
    assert_eq!(mounted(&h), camcraft_app::posting::builtin_path("Lathe"), "status: {}", h.state().state.status);
    open_window(&mut h, "Setup1");
    let at = h.get_by_role_and_label(Role::Tab, "Library").rect().center();
    click_steps(&mut h, at);
    h.run_steps(30);
    assert_eq!(h.state().state.machines_pane.browse.source, MINE, "the page opens on Mine");
    let names = drawn(&h);
    assert!(names.contains(&"Lathe".to_owned()) && names.contains(&"SHOP M".to_owned()), "the machine in use and the user's own: {names:?}");
    let at = shipped_at(&h, "Lathe");
    assert_eq!(state_at(&h, at).as_deref(), Some("in use"));
    assert_eq!(selected(&h).as_deref(), Some("Lathe"), "the setup's machine is still the selection");
    let label = row_label(&h.state().state.machines_pane.list.clone().expect("the catalogue was read")[at]);
    let row = h.get_by_label(&label).rect();
    let head = h.get_by_role_and_label(Role::Button, "Name").rect();
    let count = h.get_by_label(&h.state().state.machines_pane.rows.view().count).rect();
    assert!(row.top() >= head.bottom() && row.bottom() <= count.top(), "the row is drawn between {head:?} and {count:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
