//! #7054: the refusals that read only the setups' post options come
//! before the long checks (the streams, the stock simulation, the engine
//! run). A stale operation, which the stream build refuses first on the
//! old path, shows the order: the option refusal is named although no
//! operation could be judged. The words are the late refusals' own.
//! Provenance: our own fixtures over our own commands; no vendor material.

use camcraft_app::commands::{ActivateSetup, EditOperationParams, History, SetSetupPostOptions};
use camcraft_app::operation::OpParams;
use camcraft_app::posting;
use camcraft_app::schema::{BetweenSetups, PostOptions};
use flecs_ecs::prelude::World;

use super::{choose, doc, face, post_as, tmp};

/// The engine's refusal of the setup change (#1532) on the Carvera,
/// which declares no `afterModes`.
const UNVOICED: &str = "post blocked - 1 warning(s): operation Face1: the program changes to setup 'Setup2' after it, \
and this post script does not declare afterModes, so it cannot stop for the re-clamp - choose Run straight on \
or One file per setup under Between setups, or use a post that reads it";

/// Move an input of `name` after its generation: the stream build
/// refuses it ("regenerate before posting").
fn stale(world: &World, h: &mut History, name: &str) {
    let mut p = face();
    if let OpParams::Face { stepover, .. } = &mut p {
        *stepover = 4.0;
    }
    h.execute(world, EditOperationParams::new(world, name, p).expect("edit"));
}

#[test]
fn the_early_setup_change_refusal_keeps_the_engine_words() {
    let (world, _h) = doc();
    assert_eq!(post_as(&world, "Makera Carvera", "7054-same").expect_err("refused"), UNVOICED);
}

#[test]
fn a_setup_change_the_post_cannot_stop_for_is_named_before_any_operation_is_judged() {
    let (world, mut h) = doc();
    stale(&world, &mut h, "Face2");
    assert_eq!(post_as(&world, "Makera Carvera", "7054-stale").expect_err("refused"), UNVOICED);
    // A post that can stop keeps the late path: the stale op is named.
    let why = post_as(&world, "Fanuc", "7054-fanuc").expect_err("refused");
    assert!(why.contains("Face2") && why.contains("regenerate"), "{why}");
    // Run straight on writes no setup change: the late path again.
    choose(&world, &mut h, BetweenSetups::Continue);
    let why = post_as(&world, "Makera Carvera", "7054-on").expect_err("refused");
    assert!(why.contains("Face2") && why.contains("regenerate"), "{why}");
}

#[test]
fn setups_disagreeing_on_between_setups_are_named_before_any_operation_is_judged() {
    let (world, mut h) = doc();
    let split = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&world) };
    h.execute(&world, SetSetupPostOptions::new(&world, "Setup1", Some(split)).expect("Setup1 splits"));
    stale(&world, &mut h, "Face2");
    let dir = tmp("7054-mixed");
    let in_setup2 = "post blocked - setup 'Setup1' posts with other post options (between setups) than the active setup 'Setup2' \
- post the setups one at a time";
    // Setup2 (pause) active: the program post, and the one-file gate.
    assert_eq!(posting::post_mounts(&world, &dir.join("prog.nc")).expect_err("refused"), in_setup2);
    assert_eq!(post_as(&world, "Fanuc", "7054-gate").expect_err("refused"), in_setup2);
    // Setup1 (one file per setup) active: the per-setup files.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let why = posting::post_mounts(&world, &dir.join("prog.nc")).expect_err("refused");
    assert_eq!(
        why,
        "post blocked - setup 'Setup2' posts with other post options (between setups) than the active setup 'Setup1' \
- post the setups one at a time"
    );
    let written = std::fs::read_dir(&dir).map(Iterator::count).unwrap_or(usize::MAX);
    assert_eq!(written, 0, "a refused post writes no file");
    let _ = std::fs::remove_dir_all(&dir);
}
