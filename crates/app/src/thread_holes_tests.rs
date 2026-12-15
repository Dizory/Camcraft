//! Pins of the thread-to-hole match (#6374, S4): same axis, overlapping
//! extent, an upright axis only. Hand-made threads and holes.

use super::*;
use crate::drilling::Hole;
use crate::geo2d::Point2;
use crate::modeled_threads::ModeledThread;
use camcraft_geometry::thread_scan::{FoundThread, ScanHand};

fn thread(id: u32, xy: Option<[f64; 2]>, z: Option<[f64; 2]>) -> ThreadAt {
    ThreadAt { id, label: "M8x1.25".to_owned(), state: "not_replaceable", cause: String::new(), xy, z, major_mm: 8.17, minor_mm: 6.78 }
}

fn hole(x: f64, y: f64, floor_z: f64, entry_z: f64) -> Hole {
    Hole { xy: Point2::new(x, y), radius: 3.39, entry_z, floor_z, through: true, stepped: false }
}

#[test]
fn a_hole_on_the_axis_with_an_overlapping_extent_holds_the_thread() {
    let t = [thread(0, Some([10.0, 20.0]), Some([0.0, 15.0]))];
    assert_eq!(held_by(&t, &hole(10.0, 20.0, 0.0, 15.0)), vec![0]);
    assert_eq!(held_by(&t, &hole(10.05, 20.0, 5.0, 15.0)), vec![0], "inside the axis tolerance");
}

#[test]
fn a_hole_off_the_axis_does_not_hold_the_thread() {
    let t = [thread(0, Some([10.0, 20.0]), Some([0.0, 15.0]))];
    assert!(held_by(&t, &hole(10.0 + AXIS_MATCH_MM * 2.0, 20.0, 0.0, 15.0)).is_empty());
    assert!(held_by(&t, &hole(10.0, 20.0 - AXIS_MATCH_MM * 2.0, 0.0, 15.0)).is_empty());
}

#[test]
fn a_hole_above_or_below_the_thread_does_not_hold_it() {
    let t = [thread(0, Some([10.0, 20.0]), Some([0.0, 15.0]))];
    assert!(held_by(&t, &hole(10.0, 20.0, 16.0, 30.0)).is_empty(), "wholly above");
    assert!(held_by(&t, &hole(10.0, 20.0, -30.0, -1.0)).is_empty(), "wholly below");
}

#[test]
fn a_thread_with_no_upright_axis_is_held_by_no_hole() {
    let t = [thread(0, None, None)];
    assert!(held_by(&t, &hole(10.0, 20.0, 0.0, 15.0)).is_empty());
}

#[test]
fn two_threads_on_one_axis_are_both_named() {
    let t = [thread(0, Some([10.0, 20.0]), Some([0.0, 6.0])), thread(1, Some([10.0, 20.0]), Some([8.0, 15.0]))];
    assert_eq!(held_by(&t, &hole(10.0, 20.0, 0.0, 15.0)), vec![0, 1]);
}

fn found(origin: [f64; 3], dir: [f64; 3]) -> ModeledThread {
    ModeledThread::new(
        0,
        FoundThread {
            solid: 0,
            axis_origin: origin,
            axis_dir: dir,
            major_mm: 8.17,
            minor_mm: 6.78,
            bottom: 0.0,
            top: 15.0,
            through: true,
            ends: ["open".to_owned(), "open".to_owned()],
            pitch_mm: Some(1.25),
            starts: 1,
            hand: Some(ScanHand::Right),
            flank_deg: Some(60.0),
            turns: Some(12.0),
            causes: Vec::new(),
            not_replaceable: None,
            unverified: Vec::new(),
            thread_facets: Vec::new(),
            end_facets: Vec::new(),
        },
    )
}

const IDENTITY: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

#[test]
fn an_upright_axis_gives_its_position_and_extent_in_the_pose_frame() {
    let t = at(&found([5.0, 6.0, 1.0], [0.0, 0.0, 1.0]), Point3::new(10.0, 20.0, 30.0), IDENTITY);
    assert_eq!(t.xy, Some([15.0, 26.0]));
    assert_eq!(t.z, Some([31.0, 46.0]));
    assert_eq!((t.label.as_str(), t.state), ("M8x1.25", "ready"));
}

#[test]
fn a_leaning_axis_gives_no_position() {
    let t = at(&found([5.0, 6.0, 1.0], [0.0, 0.5, 0.866]), Point3::ZERO, IDENTITY);
    assert_eq!((t.xy, t.z), (None, None));
}

#[test]
fn a_downward_axis_gives_the_same_extent() {
    let t = at(&found([5.0, 6.0, 15.0], [0.0, 0.0, -1.0]), Point3::ZERO, IDENTITY);
    assert_eq!(t.z, Some([0.0, 15.0]));
}
