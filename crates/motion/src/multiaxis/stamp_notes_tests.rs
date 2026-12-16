//! #6181: the STAMP keeps the notes of the base plan it poses. Every
//! 5-axis operation (contour, parallel, flow, swarf, rough) reads its
//! base plan through `stamp_axes` or `stamp_axes_ruled`; a base note
//! (a fallback said on the status line) must reach the posed path.
//!
//! Provenance: project-internal invariant (cl `Toolpath::notes`); no
//! vendor material.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};

use super::stamp::{stamp_axes, stamp_axes_ruled};
use super::tilt::AxisControl;

const BASE_NOTE: &str = "base: a fallback the status line must say";

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A level floor at Z = 0 and a ball path on it (tips at Z = 0, the
/// tangent law holds at every station).
fn floor() -> Vec<Triangle> {
    vec![
        Triangle::new(
            p(-50.0, -50.0, 0.0),
            p(50.0, -50.0, 0.0),
            p(50.0, 50.0, 0.0),
        ),
        Triangle::new(
            p(-50.0, -50.0, 0.0),
            p(50.0, 50.0, 0.0),
            p(-50.0, 50.0, 0.0),
        ),
    ]
}

fn noted_base() -> Toolpath {
    let mut base = Toolpath::new(vec![
        Move::new(
            MoveKind::Rapid,
            p(-10.0, 0.0, 20.0),
            p(-10.0, 0.0, 0.0),
            None,
        ),
        Move::new(
            MoveKind::Feed,
            p(-10.0, 0.0, 0.0),
            p(10.0, 0.0, 0.0),
            Some(800.0),
        ),
    ]);
    base.notes = vec![BASE_NOTE.into(), "base: a second note".into()];
    // #7072: the first note reports lost coverage; the posed path keeps it so.
    base.lost = vec![BASE_NOTE.into()];
    base
}

fn control() -> AxisControl {
    AxisControl {
        lead_deg: 15.0,
        lag_deg: 0.0,
        max_tilt_deg: Some(60.0),
    }
}

#[test]
fn the_plane_stamp_keeps_the_base_plans_notes() {
    let base = noted_base();
    let posed = stamp_axes(&base, &floor(), 3.0, &control(), None).expect("a floor path poses");
    assert!(!posed.moves.is_empty());
    assert_eq!(
        posed.notes.get(..2),
        Some(&base.notes[..]),
        "the base notes lead the posed path's notes: {:?}",
        posed.notes
    );
    assert_eq!(posed.lost, vec![BASE_NOTE.to_owned()], "the lost mark rides the stamp (#7072)");
}

#[test]
fn the_swarf_stamp_keeps_the_base_plans_notes() {
    let base = noted_base();
    let posed = stamp_axes_ruled(
        &base,
        &floor(),
        3.0,
        &control(),
        p(1.0, 0.0, 0.0),
        &[false, false],
        0.05,
    )
    .expect("a floor path poses");
    assert!(!posed.moves.is_empty());
    assert_eq!(
        posed.notes.get(..2),
        Some(&base.notes[..]),
        "the base notes lead the posed path's notes: {:?}",
        posed.notes
    );
    assert_eq!(posed.lost, vec![BASE_NOTE.to_owned()], "the lost mark rides the stamp (#7072)");
}

#[test]
fn a_base_without_notes_stays_silent() {
    let mut base = noted_base();
    base.notes.clear();
    base.lost.clear();
    let posed = stamp_axes(&base, &floor(), 3.0, &control(), None).expect("a floor path poses");
    assert!(
        posed.notes.is_empty(),
        "the stamp adds no note of its own: {:?}",
        posed.notes
    );
}

/// #7072: every multi-axis pass that rebuilds a path from a base copies the
/// base notes with their kinds (`copy_notes_to`, `extend_notes_to`). A
/// plain copy of `notes` would drop the lost mark and read `ok`, so none is
/// left in `multiaxis/`.
#[test]
fn no_multiaxis_pass_copies_notes_without_their_kinds() {
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).expect("read multiaxis sources").flatten() {
            let path = e.path();
            if path.is_dir() {
                files(&path, out);
            } else if path.extension().is_some_and(|x| x == "rs") && !path.to_string_lossy().ends_with("_tests.rs") {
                out.push(path);
            }
        }
    }
    let mut all = Vec::new();
    files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/multiaxis"), &mut all);
    assert!(all.len() > 20, "the scan reads the multiaxis sources: {}", all.len());
    let mut plain = Vec::new();
    for f in &all {
        let text = std::fs::read_to_string(f).expect("read source");
        for (i, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            let copies = code.contains(".notes = ") && code.split(".notes = ").nth(1).is_some_and(|r| r.contains(".notes"));
            let extends = code.contains(".notes.extend(") && code.split(".notes.extend(").nth(1).is_some_and(|r| r.contains(".notes"));
            if copies || extends {
                plain.push(format!("{}:{}: {}", f.display(), i + 1, line.trim()));
            }
        }
    }
    assert!(plain.is_empty(), "copy notes with copy_notes_to / extend_notes_to: {plain:#?}");
}
