//! Gate map: covers app::posting::post_hold and app::posting::agie::gate.
//! Provenance: issue #7037 review - the Post dialog's dry hold of an Agie
//! Wire EDM job runs the checks of the real post and writes nothing.

use super::{punch, separation};
use camcraft_app::commands::{History, SetUnits};
use camcraft_app::posting::{self, AGIE_NOT_RUN};
use camcraft_app::units::Unit;

#[test]
fn a_clean_agie_job_reads_passed_with_its_not_run_line() {
    let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
    let hold = posting::post_hold(&world, false).expect("the checks pass");
    assert_eq!(hold.as_deref(), Some(AGIE_NOT_RUN), "only the controller files and the name are left");
    assert!(!std::path::Path::new("program.nc").exists(), "the dry run writes nothing");
}

#[test]
fn a_refused_agie_job_reads_failed_in_the_words_of_the_post() {
    let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
    let mut h = History::default();
    h.execute(&world, SetUnits::new(&world, Unit::Inches).expect("a real change"));
    let tmp = tempfile::tempdir().expect("temp dir");
    let real = posting::post_mounts_with_script_options(&world, &tmp.path().join("REFUSED"), Some(&separation(1.0)))
        .expect_err("the post refuses an inch document");
    let hold = posting::post_hold(&world, false).expect_err("the dry hold refuses it too");
    assert!(hold.contains("millimetre document"), "{hold}");
    assert_eq!(hold, real, "the hold gives the refusal of the real post");
}
