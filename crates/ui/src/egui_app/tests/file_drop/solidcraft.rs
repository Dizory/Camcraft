//! #10107: select the physical copies of a component from a file dropped
//! on the window. Provenance: our own tests over the shipping shell and
//! SolidCraft fixture made with solidcraft-cli.

use super::*;
use camcraft_app::{model_source, project};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

const TITLE: &str = "Choose SolidCraft bodies";
const IMPORT: &str = "Import selected";

fn open(h: &mut Harness<'static, ShellUi>) {
    let path = cube_path().with_file_name("sc_component_linked_twice.sc");
    drop_files(h, &[&path]);
    assert!(
        h.state().state.solidcraft_choice().is_some(),
        "{}",
        h.state().state.status
    );
    assert!(
        h.query_by_role_and_label(Role::Window, TITLE).is_some(),
        "the chooser is visible"
    );
    for label in ["part:1 / Plate", "part:2 / Plate"] {
        assert!(
            h.query_by_role_and_label(Role::CheckBox, label).is_some(),
            "{label}"
        );
    }
    assert!(
        h.get_by_role_and_label(Role::Button, IMPORT)
            .accesskit_node()
            .is_disabled(),
        "no body is chosen by default"
    );
}

fn import(h: &mut Harness<'static, ShellUi>) {
    h.run_steps(2);
    let button = h.get_by_role_and_label(Role::Button, IMPORT);
    assert!(!button.accesskit_node().is_disabled());
    button.click();
    h.run_steps(2);
    h.state_mut().state.settle();
    h.run();
    assert!(
        h.state().state.solidcraft_choice().is_none(),
        "{}",
        h.state().state.status
    );
}

fn new_x_bounds(h: &Harness<'static, ShellUi>, before: &[String]) -> Vec<(f64, f64)> {
    let world = &h.state().state.world;
    let mut bounds: Vec<_> = model::model_entities(world)
        .into_iter()
        .filter(|(name, _)| !before.contains(name))
        .map(|(name, entity)| {
            assert!(
                model_source::of(world, &entity).is_none(),
                "{name} is an independent copy"
            );
            let bounds = model::entity_world_aabb(world, &entity).expect("imported bounds");
            (bounds.min.x, bounds.max.x)
        })
        .collect();
    bounds.sort_by(|a, b| a.0.total_cmp(&b.0));
    bounds
}

#[test]
fn cancelling_the_dropped_solidcraft_chooser_preserves_document_and_history() {
    let mut h = shell_harness();
    let state = &h.state().state;
    let before = project::save_text(&state.world).expect("before drop");
    let revision = state.history.revision();
    open(&mut h);
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    let state = &h.state().state;
    assert!(state.solidcraft_choice().is_none());
    assert!(h.query_by_role_and_label(Role::Window, TITLE).is_none());
    assert_eq!(
        project::save_text(&state.world).expect("after cancel"),
        before
    );
    assert_eq!(state.history.revision(), revision);
}

#[test]
fn select_all_imports_dropped_solidcraft_copies_in_place_with_one_undo() {
    let mut h = shell_harness();
    let before = names(&h);
    let history = h.state().state.history.done_len();
    open(&mut h);
    h.get_by_role_and_label(Role::Button, "Select all").click();
    import(&mut h);
    let actual = new_x_bounds(&h, &before);
    assert_eq!(actual.len(), 2);
    for ((lo, hi), (want_lo, want_hi)) in actual.into_iter().zip([(0.0, 40.0), (60.0, 100.0)]) {
        assert!(
            (lo - want_lo).abs() < 1e-6 && (hi - want_hi).abs() < 1e-6,
            "{lo}..{hi}"
        );
    }
    let state = &mut h.state_mut().state;
    assert_eq!(state.history.done_len(), history + 1);
    assert!(state.history.undo(&state.world));
    assert_eq!(names(&h), before);
}

#[test]
fn a_root_body_can_supply_stock_without_importing_the_other_body() {
    // Original fixture made with solidcraft-cli 0.77.0, in mm. Two new
    // bodies: Plate (40 x 30 x 10 at the origin), Stop (8 x 12 x 5 at 60,2,3).
    let mut h = shell_harness();
    let before = names(&h);
    let path = cube_path().with_file_name("sc_two_root_boxes.sc");
    drop_files(&mut h, &[&path]);
    let window = h.get_by_role_and_label(Role::Window, TITLE);
    assert!(
        window
            .query_by_role_and_label(Role::CheckBox, "Stop")
            .is_some()
    );
    window
        .get_by_role_and_label(Role::CheckBox, "Plate")
        .click();
    h.run_steps(3);
    let window = h.get_by_role_and_label(Role::Window, TITLE);
    window.get_by_role_and_label(Role::Button, "Stock").click();
    h.run_steps(2);
    import(&mut h);
    let state = &mut h.state_mut().state;
    let world = &state.world;
    let plate = model::find_by_name(world, "Plate").expect("blank");
    assert_eq!(
        camcraft_app::stock_source::stock_only_model(world),
        Some(plate)
    );
    assert!(model::find_by_name(world, "Stop").is_none());
    assert!(state.history.undo(world));
    assert_eq!(names(&h), before);
}

#[test]
fn a_fixture_choice_applies_to_the_selected_copy() {
    let mut h = shell_harness();
    open(&mut h);
    h.get_by_role_and_label(Role::CheckBox, "part:2 / Plate")
        .click();
    h.run_steps(3);
    let window = h.get_by_role_and_label(Role::Window, TITLE);
    window
        .get_by_role_and_label(Role::Button, "Fixture")
        .click();
    h.run_steps(2);
    let name = h.state().state.solidcraft_choice().expect("chooser").rows[1]
        .name
        .clone();
    import(&mut h);
    let world = &h.state().state.world;
    let entity = model::find_by_name(world, &name).expect("fixture");
    assert!(model::is_fixture(world, &entity));
}

#[test]
fn choosing_one_dropped_solidcraft_instance_leaves_its_sibling_out() {
    let mut h = shell_harness();
    let before = names(&h);
    open(&mut h);
    h.get_by_role_and_label(Role::CheckBox, "part:2 / Plate")
        .click();
    import(&mut h);
    let actual = new_x_bounds(&h, &before);
    assert_eq!(actual.len(), 1);
    let (lo, hi) = actual[0];
    assert!(
        (lo - 60.0).abs() < 1e-6 && (hi - 100.0).abs() < 1e-6,
        "{lo}..{hi}"
    );
}
