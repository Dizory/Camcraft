//! #7966: `camcraft-sim check` names a cut made with the spindle stopped.
//! Provenance: the issue's fanuc program. No vendor material.

use super::args::{self, Parsed};
use super::judge;
use crate::{EXIT_FAILED, EXIT_NOT_JUDGED};

fn judge_text(tag: &str, text: &str, tools: &str) -> super::report::Report {
    let path = std::env::temp_dir().join(format!("camcraft-7966-{tag}-{}.nc", std::process::id()));
    std::fs::write(&path, text).expect("write program");
    let args = vec![
        path.display().to_string(),
        "--dialect".into(),
        "fanuc".into(),
        "--stock".into(),
        "-40,-20,-10,40,20,0".into(),
        "--tools".into(),
        tools.into(),
        "--wcs".into(),
        "G54=0,0,50".into(),
        "--start".into(),
        "-30,0,100".into(),
    ];
    let parsed = args::parse(&args).expect("arguments");
    let Parsed::Run(a) = parsed else {
        panic!("help");
    };
    let report = judge(&a).unwrap_or_else(|e| panic!("judge: {e}"));
    let _ = std::fs::remove_file(&path);
    report
}

const CUT: &str = "\
G21
G90 G17 G94 G54 G40 G49 G80
T1 M6
G43 H1
G0 X-30. Y0. Z10.
G0 Z2.
G1 Z-2. F300.
G1 X30. F600.
G0 Z10.
M30
";

#[test]
fn a_stopped_spindle_cut_fails_on_the_nc_line() {
    let report = judge_text("cut", CUT, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(
        text.contains("line 7") && text.to_ascii_lowercase().contains("spindle"),
        "{text}"
    );
    assert!(
        text.contains("line 8") && text.to_ascii_lowercase().contains("spindle"),
        "{text}"
    );
    assert!(text.contains("PASS        stock"), "{text}");
    assert_eq!(report.exit_code(), EXIT_FAILED, "{text}");
}

const SPINNING: &str = "\
G21
G90 G17 G94 G54 G40 G49 G80
T1 M6
S8000 M3
G43 H1
G0 X-30. Y0. Z10.
G0 Z2.
G1 Z-2. F300.
G1 X30. F600.
G0 Z10.
M30
";

#[test]
fn a_running_spindle_is_not_a_stopped_cut() {
    let report = judge_text("run", SPINNING, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(text.contains("PASS        spindle"), "{text}");
    assert!(!text.contains("FAIL        spindle"), "{text}");
    assert_eq!(report.exit_code(), EXIT_NOT_JUDGED, "{text}");
}

#[test]
fn a_touch_probe_with_the_spindle_stopped_is_exempt() {
    let report = judge_text("probe", CUT, "T1=10:probe:flute=20:holder=40x50");
    let text = report.text();
    assert!(text.contains("PASS        spindle"), "{text}");
    assert!(!text.contains("FAIL        spindle"), "{text}");
    assert_eq!(report.exit_code(), EXIT_NOT_JUDGED, "{text}");
}
