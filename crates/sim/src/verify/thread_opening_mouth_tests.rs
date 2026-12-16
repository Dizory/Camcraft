//! Unit pins of the mouth grant read on the drawn wall circle and on a
//! through bore's exit plane (`thread_opening::mouth_facets`,
//! `ThreadBore::holds_mouth`): our own synthetic mouth plate; no vendor
//! material consulted.

use super::tests::{RIM, mouth_bore, mouth_plate};
use super::*;

/// A declared wire insert's bore is drawn at the insert's nominal: its
/// mouth is the face sewn to the nominal rim, cut out to the declared
/// major. Undeclared, the same rim is no thread's rim.
#[test]
fn an_insert_bores_mouth_is_sewn_to_its_nominal_rim() {
    let (faces, rimless) = mouth_plate();
    let sti = ThreadBore { minor: RIM + 0.0648, major: RIM + 0.3354, insert: Some(RIM), ..mouth_bore() };
    assert_eq!(mouth_facets(&faces, &[sti]).get(&rimless), Some(&vec![0]));
    assert!(mouth_facets(&faces, &[ThreadBore { insert: None, ..sti }]).is_empty());
    // The grant reads the nominal: a ring facet past it, the cut inside
    // the major circle (tip 3.0 + edge 2.3 = 5.3); past the major convicts.
    let (inside, past) = (Point3::new(3.0, 0.0, 19.0), Point3::new(3.1, 0.0, 19.0));
    assert!(sti.holds_mouth(&faces[rimless], inside, inside, 2.3, 0.01));
    assert!(!sti.holds_mouth(&faces[rimless], past, past, 2.3, 0.01));
}

/// The same plate turned over (Z' = 20 - Z): its bore now exits
/// downward through the Z' 0 face, and that face's ring is the exit's
/// mouth for a through bore - facing down, sewn to the rim wall's foot.
#[test]
fn a_through_bores_exit_face_joined_to_its_rim_is_proved() {
    let (faces, rimless) = mouth_plate();
    let flip = |v: Point3| Point3::new(v.x, v.y, 20.0 - v.z);
    let faces: Vec<_> = faces.iter().map(|t| Triangle::new(flip(t.a), flip(t.c), flip(t.b))).collect();
    let through = ThreadBore { top: 10.0, exit: Some(0.0), opening_floor: None, ..mouth_bore() };
    assert_eq!(mouth_facets(&faces, &[through]).get(&rimless), Some(&vec![0]));
    // Blind (no exit), the face below is no mouth.
    assert!(!mouth_facets(&faces, &[ThreadBore { exit: None, ..through }]).contains_key(&rimless));
    let (inside, past) = (Point3::new(3.0, 0.0, -0.3), Point3::new(3.4, 0.0, -0.3));
    assert!(through.holds_mouth(&faces[rimless], inside, inside, 2.3, 0.01));
    assert!(!through.holds_mouth(&faces[rimless], past, past, 2.3, 0.01));
}
