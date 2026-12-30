//! The file revision and active document behind the chooser (#10107).
//! Provenance: CamCraft's own saved SolidCraft test designs.

use super::*;
use crate::state::CommandKind;

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/models")
        .join(name)
}

fn begin(path: PathBuf) -> State {
    let mut state = State::new();
    state.run(CommandKind::ImportFile(path));
    state.settle();
    assert!(state.choosing_bodies(), "{}", state.status);
    state
}

#[test]
fn a_changed_design_cannot_redirect_a_body_pick() {
    let staged =
        std::env::temp_dir().join(format!("cc-chooser-{}-revision.sc", std::process::id()));
    std::fs::copy(sample("sc_component_linked_twice.sc"), &staged).expect("copy assembly");
    let mut state = begin(staged.clone());
    let history = state.history.revision();
    state.solidcraft_choice_mut().expect("chooser").rows[0].checked = true;
    std::fs::copy(sample("sc_component_moved.sc"), &staged).expect("replace assembly");
    state.run(CommandKind::ResolveSolidcraft(true));
    state.settle();
    std::fs::remove_file(staged).expect("remove copy");
    assert_eq!(state.history.revision(), history);
    assert!(model::model_entities(&state.world).is_empty());
    assert!(
        state
            .import_failure()
            .as_ref()
            .is_some_and(|f| f.cause().contains("file changed"))
    );
}

#[test]
fn a_queued_fixture_keeps_its_binding_and_waits_for_the_chooser() {
    let mut state = begin(sample("sc_component_linked_twice.sc"));
    state.import_with_binding(sample("cube.stl"), Some(None));
    state.settle();
    assert!(model::model_entities(&state.world).is_empty());
    let dialog = state.solidcraft_choice_mut().expect("first choice");
    dialog.filter = "PART:2".into();
    dialog.filter_changed();
    assert_eq!(dialog.matching, vec![1]);
    dialog.rows[1].checked = true;
    let name = dialog.rows[1].name.clone();
    state.run(CommandKind::ResolveSolidcraft(true));
    state.settle();
    let part = model::find_by_name(&state.world, &name).expect("selected plate");
    let fixture = model::find_by_name(&state.world, "cube").expect("queued fixture");
    assert!(!model::is_fixture(&state.world, &part));
    assert!(model::is_fixture(&state.world, &fixture));
}

#[test]
fn a_name_collision_keeps_the_chooser_and_the_original_document() {
    let mut state = begin(sample("sc_component_linked_twice.sc"));
    let history = state.history.revision();
    for row in &mut state.solidcraft_choice_mut().expect("choice").rows {
        row.name = "Vise".into();
        row.checked = true;
    }
    state.run(CommandKind::ResolveSolidcraft(true));
    state.settle();
    let choice = state.solidcraft_choice().expect("choice preserved");
    assert!(choice.error.as_ref().is_some_and(|s| s.contains("Vise")));
    assert!(choice.rows.iter().all(|row| row.checked));
    assert_eq!(state.history.revision(), history);
    assert!(model::model_entities(&state.world).is_empty());
}
