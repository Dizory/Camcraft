//! #5465 in the shell: a setup whose machine turns the work on a rotary
//! shows its WCS origin from the rotary pivot under the rotary rows. Not
//! stated is its own state, named with the post's need; the check box
//! states [0, 0, 0] or clears the figure, and each committed X, Y or Z is
//! one undoable `SetSetupWcsFromPivot`. Text that is no finite number, and
//! a figure past the command's 100000 mm, are refused at the field with
//! their reason and queue nothing. End to end: the shipped first 4-axis
//! part without its figure is refused at post by name, and posts its own
//! program once the page states the figure.
//! Provenance: our own tests over our own shell, command and example.

use super::*;
use crate::egui_app::setup_rotary_pivot::{NEEDED, NOT_STATED, ON_PIVOT, STATE_PIVOT, field_name};
use crate::state::SetupPage;
use camcraft_app::posting::swing_pivot::{self, PIVOT_NOT_STATED};
use egui::accesskit::Role;

const ARC4: &str = "Tormach 770MX + microARC 4";
type H = Harness<'static, ShellUi>;

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn stated(h: &H) -> Option<[f64; 3]> {
    swing_pivot::stated(&h.state().state.world, Some("Setup1"))
}

fn done(h: &H) -> usize {
    h.state().state.history.done_len()
}

/// The microARC 4 (a level A that turns the work) with Setup1 on its
/// Machine page, tall enough for the rows under the rotary rows.
fn arc4_page(value: Option<[f64; 3]>) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::LoadBuiltinMachine(ARC4.into()));
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        if value.is_some() {
            st.pending.push_back(CommandKind::SetupWcsFromPivot { setup: "Setup1".into(), value });
        }
    }
    h.run_steps(3);
    open_machine_page(&mut h);
    h
}

fn open_machine_page(h: &mut H) {
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    h.run_steps(3);
    h.get_by_label(STATE_PIVOT).scroll_to_me();
    h.run_steps(6);
}

fn click_state_box(h: &mut H) {
    h.get_by_label(STATE_PIVOT).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(STATE_PIVOT).click();
    h.run_steps(3);
}

/// Type `text` into the `axis` field the way a user does, and press Enter.
fn type_into(h: &mut H, axis: &str, text: &str) {
    let name = field_name(axis);
    h.get_by_role_and_label(Role::SpinButton, &name).scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::SpinButton, &name).click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_role_and_label(Role::SpinButton, &name).type_text(text);
    h.run();
    h.key_press(Key::Enter);
    h.run_steps(3);
}

#[test]
fn the_figure_is_one_undoable_command_and_clears_to_none() {
    let mut state = State::new();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    let figure = |s: &State| swing_pivot::stated(&s.world, Some("Setup1"));
    run(&mut state, CommandKind::SetupWcsFromPivot { setup: "Setup1".into(), value: Some([1.0, -2.0, 30.0]) });
    assert_eq!(figure(&state), Some([1.0, -2.0, 30.0]));
    run(&mut state, CommandKind::SetupWcsFromPivot { setup: "Setup1".into(), value: Some([f64::NAN, 0.0, 0.0]) });
    assert_eq!(figure(&state), Some([1.0, -2.0, 30.0]), "a non-finite figure is refused by the command");
    run(&mut state, CommandKind::SetupWcsFromPivot { setup: "Setup1".into(), value: None });
    assert_eq!(figure(&state), None, "clear is the same command with None");
    run(&mut state, CommandKind::Undo);
    assert_eq!(figure(&state), Some([1.0, -2.0, 30.0]), "undo restores the cleared figure");
    run(&mut state, CommandKind::Undo);
    assert_eq!(figure(&state), None, "one step for each edit");
}

#[test]
fn the_page_states_edits_undoes_and_clears_the_figure() {
    let mut h = arc4_page(None);
    assert!(h.query_by_label(NOT_STATED).is_some(), "not stated is shown as its own state");
    assert!(h.query_by_label(NEEDED).is_some(), "the hint says the post needs it");
    assert!(h.query_by_label(&field_name("X")).is_none(), "no fields until the setup states a figure");

    let before = done(&h);
    click_state_box(&mut h);
    assert_eq!(stated(&h), Some([0.0; 3]), "the box states the origin on the pivot");
    assert_eq!(done(&h), before + 1, "one step");
    assert!(h.query_by_label(ON_PIVOT).is_some(), "the zero figure is said in words");
    assert!(h.query_by_label(NOT_STATED).is_none());

    type_into(&mut h, "Z", "-12.5");
    assert_eq!(stated(&h), Some([0.0, 0.0, -12.5]), "the typed Z lands through the command");
    assert_eq!(done(&h), before + 2, "one step for the edit");
    assert!(h.query_by_label(ON_PIVOT).is_none());

    run(&mut h.state_mut().state, CommandKind::Undo);
    h.run_steps(2);
    assert_eq!(stated(&h), Some([0.0; 3]), "undo restores the figure");

    click_state_box(&mut h);
    assert_eq!(stated(&h), None, "clearing the box clears the figure");
    assert_eq!(done(&h), before + 2, "clear is one step");
    assert!(h.query_by_label(NOT_STATED).is_some(), "back to not stated");
}

#[test]
fn non_finite_and_too_large_input_is_refused_at_the_field() {
    const FIGURE: [f64; 3] = [1.0, 2.0, 3.0];
    let mut h = arc4_page(Some(FIGURE));
    let before = done(&h);

    for text in ["inf", "NaN", "1e400"] {
        type_into(&mut h, "X", text);
        assert_eq!(stated(&h), Some(FIGURE), "{text}: the figure is kept");
        assert_eq!(done(&h), before, "{text}: no command");
        assert!(h.query_by_label("Enter a finite number; previous value kept.").is_some(), "{text}: the field says why");
    }

    type_into(&mut h, "Y", "200000");
    assert_eq!(stated(&h), Some(FIGURE), "past 100000 mm: the figure is kept");
    assert_eq!(done(&h), before, "past 100000 mm: no command");
    assert!(h.state().state.pending.is_empty(), "nothing queued");
    let why = "Refused: the WCS origin from the rotary pivot must be three finite coordinates within 100000 mm";
    assert!(h.query_by_label_contains(why).is_some(), "the field says why");

    type_into(&mut h, "Y", "-7.25");
    assert_eq!(stated(&h), Some([1.0, -7.25, 3.0]), "a figure in range lands");
    assert_eq!(done(&h), before + 1);
    assert!(h.query_by_label_contains(why).is_none(), "the refusal goes with the next figure that lands");
}

/// The executable lines of an NC program (its comments name the file).
fn program(path: &std::path::Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines().filter(|l| !l.starts_with('(')).map(str::to_owned).collect()
}

fn post(h: &mut H, out: &std::path::Path) -> Option<String> {
    h.state_mut().state.pending.push_back(CommandKind::PostProgramFile(out.to_path_buf()));
    h.run_steps(3);
    h.state().state.post_refusal.as_ref().map(|r| r.reason.clone())
}

/// The shipped first 4-axis part with its figure removed, as a UI user
/// had it before the page could state one: refused at post by name, and
/// once the page's check box states the origin on the A line (it is
/// there: G54 Y0 Z0 on the centreline) it posts the shipped program.
#[test]
fn a_rotary_project_without_the_figure_posts_once_the_page_states_it() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("examples/first-4axis-part.camproj")).expect("the shipped example");
    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("the example parses");
    let setup = doc["entities"]
        .as_array_mut()
        .and_then(|es| es.iter_mut().find(|e| e["name"] == "Setup1"))
        .and_then(|e| e["setup"].as_object_mut())
        .expect("the example's Setup1");
    assert!(setup.remove("wcs_from_pivot").is_some(), "the example states its figure");
    let dir = std::env::temp_dir().join(format!("camcraft-5465-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let project = dir.join("no-pivot.camproj");
    std::fs::write(&project, serde_json::to_string_pretty(&doc).expect("json")).expect("write the project");
    let out = dir.join("first-4axis-part.nc");
    let _ = std::fs::remove_file(&out);

    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.pending.push_back(CommandKind::OpenProjectFile(project));
    h.run_steps(3);
    assert_eq!(stated(&h), None, "the project states no figure");
    let why = post(&mut h, &out).expect("refused at post");
    assert!(why.contains(PIVOT_NOT_STATED) && why.contains("Setup1"), "refused by name: {why}");
    assert!(!out.exists(), "a refused post writes nothing");

    open_machine_page(&mut h);
    assert!(h.query_by_label(NOT_STATED).is_some());
    click_state_box(&mut h);
    assert_eq!(stated(&h), Some([0.0; 3]));
    assert_eq!(post(&mut h, &out), None, "posts once stated (status: {})", h.state().state.status);
    assert!(h.state().state.status.starts_with("posted"), "{}", h.state().state.status);
    assert_eq!(program(&out), program(&root.join("examples/first-4axis-part.nc")), "the shipped program");
    let _ = std::fs::remove_dir_all(&dir);
}
