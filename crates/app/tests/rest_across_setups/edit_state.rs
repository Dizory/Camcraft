//! #6387 slice 3: the edit state of the rest pass of a carried setup.
//! Provenance: our own fixtures of the parent suite; no vendor material.

use super::*;
use camcraft_app::operation::EditState;

/// #6387: "check to rerun" says that only the earlier operations changed.
/// The rest term of a carried setup also holds the origin stock, so a
/// change there, or a new path in Setup1, reads "regenerate" in Setup2.
#[test]
fn a_carried_setups_rest_never_reads_check_to_rerun() {
    let edit_state = |world: &World| operation::edit_state_of(world, &model::find_by_name(world, "Rest2").expect("Rest2"));
    let regenerate_rough = |world: &World, h: &mut History| {
        let edit = EditOperationParams::new(world, "Rough1", pocket(14.0, 4.0, false)).expect("edit");
        h.execute(world, edit);
        h.execute(world, GenerateOperation::new(world, "Rough1").expect("regenerate"));
    };

    // Control: in one setup a new path ahead is the only move.
    let (world, mut h) = program(Second::None);
    assert_eq!(edit_state(&world), EditState::Current);
    regenerate_rough(&world, &mut h);
    assert_eq!(edit_state(&world), EditState::RerunCheck, "same setup: only the program ahead moved");

    // Carried: the origin stock is an input of the rest term.
    let (world, mut h) = program(Second::SameAs);
    assert_eq!(edit_state(&world), EditState::Current);
    let taller = StockShape::Box { dx: 40.0, dy: 40.0, dz: 24.0 };
    h.execute(&world, SetStock::new(&world, taller, Location::default()).expect("origin stock"));
    assert_eq!(status(&world, "Rest2"), OpStatus::Stale, "the origin stock moves the stamp");
    assert_eq!(edit_state(&world), EditState::Regenerate, "the origin stock is not an earlier operation");
    assert!(h.undo(&world));
    assert_eq!(edit_state(&world), EditState::Current);

    // Carried: a new path in Setup1 reads the stricter word as well.
    regenerate_rough(&world, &mut h);
    assert_eq!(status(&world, "Rest2"), OpStatus::Stale);
    assert_eq!(edit_state(&world), EditState::Regenerate, "a carried chain never reads check to rerun");
}
