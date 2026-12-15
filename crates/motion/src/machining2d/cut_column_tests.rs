//! #7116 unit pins for the stand-in marks of a pass restart's last resort:
//! a named plunge into material on a ladder that is not start-side is
//! marked for the `stand_in_dive` warning (as Slot's dive is), the
//! start-side ladder keeps its own stand-in mark, and the cut-column
//! descent is a named stand-in entry but not a dive.
//!
//! Provenance: our own fixtures.

use super::super::entry_warn::mark_stand_in;
use super::super::levels::Motion;
use super::super::{STAND_IN_DIVE_NOTE, entry_warnings, is_entry_stand_in, is_stand_in_dive};
use super::CUT_COLUMN_TAIL;
use crate::cl::PathBuilder;
use crate::entry::Entry3D;
use crate::geometry::Point3;
use crate::verify::Warning;

const PLUNGED: &str = "entry: the pass start (1.000, 2.000) at Z -3.000 is in material and the helix would cross prior cuts, \
     and no ramp fits clear of prior cuts - plunged into material at the plunge feed";

fn column() -> String {
    format!("entry: the pass start (1.000, 2.000) at Z -3.000 is in material and the helix would cross prior cuts - down the cut column at (4.000, 2.000) {CUT_COLUMN_TAIL}")
}

/// The warnings of a path whose only note is `note`, pushed as the
/// ladder's `Descent::Named` push does it.
fn marked(note: &str, start_side: bool) -> (Vec<String>, Vec<Warning>) {
    let m = Motion::new(5.0, None, 500.0, 100.0).with_entry(Entry3D::Helix, 1.0).with_top(0.0).with_cleared_links(start_side);
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, 5.0));
    b.note_once(note);
    mark_stand_in(&mut b, &m, Some(note));
    let t = b.finish();
    let w = entry_warnings(&t, false);
    (t.notes, w)
}

#[test]
fn a_named_plunge_into_material_is_a_stand_in_dive_warning() {
    assert!(is_stand_in_dive(PLUNGED), "the plunge note names a dive");
    let (notes, w) = marked(PLUNGED, false);
    assert!(notes.iter().any(|n| n == STAND_IN_DIVE_NOTE), "marked: {notes:?}");
    assert_eq!(w, vec![Warning::StandInDive { at: 0, dives: 1 }], "{notes:?}");
}

#[test]
fn a_start_side_plunge_keeps_its_entry_stand_in_mark() {
    let (notes, w) = marked(PLUNGED, true);
    assert!(!notes.iter().any(|n| n == STAND_IN_DIVE_NOTE), "{notes:?}");
    assert!(matches!(w.as_slice(), [Warning::EntryStandIn { entries: 1, .. }]), "{w:?}");
}

#[test]
fn the_cut_column_descent_is_a_stand_in_entry_not_a_dive() {
    let note = column();
    assert!(is_entry_stand_in(&note) && !is_stand_in_dive(&note), "{note}");
    let (notes, w) = marked(&note, false);
    assert_eq!(w, Vec::new(), "no dive into material: {notes:?}");
    let (_, w) = marked(&note, true);
    assert!(matches!(w.as_slice(), [Warning::EntryStandIn { entries: 1, .. }]), "{w:?}");
}
