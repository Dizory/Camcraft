//! Default machine selection through the existing setup action.
//! Provenance: our own setup and machine library behavior (#6570).

use camcraft_app::commands::{CreateSetup, SelectPost};
use camcraft_app::schema::PostRef;
use camcraft_app::{posting, project, setup, setup_mount};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::{blank_harness, CommandKind, State, UiTarget};
use crate::state::SetupPage;

const MACHINE: &str = "grblHAL 3-axis";

fn create(state: &mut State) {
    state.run(CommandKind::CreateSetup { name: None, datum_from: None });
}

fn fresh_state() -> State {
    let mut state = State::new();
    state.machines_pane.user_dir = Some(None);
    state
}

#[test]
fn create_first_setup_shows_the_default_on_its_settings_page() {
    let mut h = blank_harness();
    let path = posting::builtin_path(MACHINE);
    h.state_mut().state.session_prefs.library.default_machine = Some(path.clone());
    h.state_mut().state.session_prefs.library.default_post = Some("Haas".into());
    h.run();
    h.get_by_role_and_label(Role::Button, "Setups").click();
    h.run_steps(2);
    h.get_by_label("Create first setup").click();
    h.run_steps(2);

    let world = &h.state().state.world;
    assert_eq!(setup::active(world).as_deref(), Some("Setup1"));
    assert_eq!(setup_mount::machine_of(world, Some("Setup1")).0, path);
    assert_eq!(setup_mount::post_of(world, Some("Setup1")), PostRef::Named("grblHAL".into()));

    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    h.run_steps(3);
    h.get_by_label("Change Machine");
    h.get_by_label(MACHINE);
}

#[test]
fn no_default_machine_keeps_the_legacy_project_bytes() {
    let mut interactive = fresh_state();
    let mut legacy = fresh_state();
    for _ in 0..2 {
        create(&mut interactive);
        let command = CreateSetup::new(&legacy.world, None, None).expect("legacy setup");
        legacy.history.execute(&legacy.world, command);
        assert_eq!(
            project::save_text(&interactive.world).expect("save interactive project").as_bytes(),
            project::save_text(&legacy.world).expect("save legacy project").as_bytes(),
        );
    }
}

#[test]
fn changing_the_default_does_not_change_live_redone_or_opened_setups() {
    let mut state = fresh_state();
    state.session_prefs.library.default_machine = Some(posting::builtin_path(MACHINE));
    create(&mut state);
    let saved = project::save_text(&state.world).expect("save mounted setup");
    let folder = super::super::machines_edit::user_dir("change-default");
    let path = folder.join("saved.camproj");
    std::fs::write(&path, &saved).expect("write project");

    let other = posting::builtin_path("VMC 3-axis");
    state.session_prefs.library.default_machine = Some(other.clone());
    assert_eq!(project::save_text(&state.world).expect("save after changing preference"), saved);
    state.run(CommandKind::Undo);
    assert!(setup::names(&state.world).is_empty());
    state.run(CommandKind::Redo);
    assert_eq!(project::save_text(&state.world).expect("save after redo"), saved);

    let mut reopened = fresh_state();
    reopened.session_prefs.library.default_machine = Some(other);
    reopened.run(CommandKind::OpenProjectFile(path.clone()));
    assert_eq!(reopened.project_path.as_ref(), Some(&path));
    assert_eq!(project::save_text(&reopened.world).expect("save reopened project"), saved);
    assert_eq!(std::fs::read_to_string(path).expect("saved project on disk"), saved);
    std::fs::remove_dir_all(folder).expect("remove project fixture");
}

fn assert_no_mount(state: &State, identity: &str, reason: &str, before: u64) {
    assert_eq!(setup::active(&state.world).as_deref(), Some("Setup1"));
    assert_eq!(state.history.done_len(), 1);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")), Default::default());
    assert_eq!(setup_mount::post_of(&state.world, Some("Setup1")), PostRef::Builtin);
    assert_eq!(state.status.serial(), before + 1, "one message for the create action");
    assert!(state.feedback.is_none(), "the warning must not be repeated in Properties");
    let message = state.status.as_str();
    assert!(message.contains(identity) && message.contains(reason), "{message}");
}

#[test]
fn a_missing_default_keeps_the_setup_and_shows_one_warning() {
    let mut h = blank_harness();
    let id = "unlisted-6570.mch";
    h.state_mut().state.session_prefs.library.default_machine = Some(id.into());
    h.run();
    h.get_by_role_and_label(Role::Button, "Setups").click();
    h.run_steps(2);
    let before = h.state().state.status.serial();
    h.get_by_label("Create first setup").click();
    h.run_steps(2);
    let state = &h.state().state;
    assert_no_mount(state, id, "missing from the library", before);
    h.get_by_label(&format!("! {}", state.status));
    assert!(h.query_by_label(state.status.as_str()).is_none());
}

fn machine_fixture(model: &str, min_x: i32, post: Option<&str>) -> String {
    let mut machine = serde_json::json!({
        "general": { "model": model, "kind": "mill" },
        "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
            { "name": "X", "type": "linear", "travel": { "min": min_x, "max": 5 } },
            { "name": "Y", "type": "linear" },
            { "name": "Z", "type": "linear" }
        ] } }
    });
    if let Some(post) = post {
        machine["controller"] = serde_json::json!({ "post": post });
    }
    machine.to_string()
}

fn user_machine(model: &str, min_x: i32, post: Option<&str>) -> (State, std::path::PathBuf) {
    let folder = super::super::machines_edit::user_dir(model);
    let path = folder.join(format!("{model}.mch"));
    std::fs::write(&path, machine_fixture(model, min_x, post)).expect("write fixture");
    let mut state = fresh_state();
    state.machines_pane.user_dir = Some(Some(folder.clone()));
    state.session_prefs.library.default_machine = Some(path.display().to_string());
    (state, folder)
}

#[test]
fn a_refused_default_keeps_the_setup_and_names_the_validation_reason() {
    let model = "Travel fixture";
    let (mut state, folder) = user_machine(model, 10, None);
    let before = state.status.serial();
    create(&mut state);
    std::fs::remove_dir_all(folder).expect("remove fixture folder");
    assert_no_mount(&state, model, "X travel: min 10 must be below max 5", before);
}

#[test]
fn a_default_with_an_unknown_post_keeps_the_setup_and_names_the_post() {
    let model = "Post fixture";
    let (mut state, folder) = user_machine(model, -10, Some("Unknown fixture post"));
    let before = state.status.serial();
    create(&mut state);
    std::fs::remove_dir_all(folder).expect("remove fixture folder");
    assert_no_mount(&state, model, "Unknown fixture post is not a built-in post", before);
}

#[test]
fn a_default_machine_without_its_own_post_does_not_take_the_preference_post() {
    let model = "Machine without a post";
    let (mut state, folder) = user_machine(model, -10, None);
    state.session_prefs.library.default_post = Some("grblHAL".into());
    create(&mut state);
    std::fs::remove_dir_all(folder).expect("remove fixture folder");
    let mount = setup_mount::machine_of(&state.world, Some("Setup1"));
    assert_eq!(mount.1.as_ref().map(|m| m.model.as_str()), Some(model));
    assert_eq!(setup_mount::post_of(&state.world, Some("Setup1")), PostRef::Builtin);
}

#[test]
fn a_default_machines_post_leaves_the_users_post_choice_in_place() {
    let mut state = fresh_state();
    let post = PostRef::Named("Haas".into());
    let pick = SelectPost::new(&state.world, post.clone()).expect("post choice");
    state.history.execute(&state.world, pick);
    let path = posting::builtin_path(MACHINE);
    state.session_prefs.library.default_machine = Some(path.clone());
    create(&mut state);
    assert_eq!(setup_mount::machine_of(&state.world, Some("Setup1")).0, path);
    assert_eq!(setup_mount::post_of(&state.world, Some("Setup1")), post);
}
