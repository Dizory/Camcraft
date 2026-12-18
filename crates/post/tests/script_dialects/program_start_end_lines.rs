//! #7217: PathPilot `recordVideo` / `photoAtEnd` (`M301` / `M303` / `M302`) and
//! generic `programStartLines` / `programEndLines` with tracked-state guard.
//! Provenance: Tormach PathPilot M-code reference (`M301`/`M302`/`M303`),
//! RS-274 tracked machine-state words (#7216/#7217).
//! Gate map: covers assets/posts/tormach.cps, assets/posts/linuxcnc.cps,
//! assets/posts/fanuc.cps, assets/posts/haas.cps, assets/posts/mach3.cps,
//! assets/posts/mach4.cps, assets/posts/grblhal.cps,
//! camcraft_post::post::options, camcraft_post::post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::options::{declared_options, OptionKind};
use camcraft_post::post::{engine, machine};
use serde_json::json;

const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");
const LINUXCNC: &str = include_str!("../../../../assets/posts/linuxcnc.cps");
const FANUC: &str = include_str!("../../../../assets/posts/fanuc.cps");
const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");
const MACH3: &str = include_str!("../../../../assets/posts/mach3.cps");
const MACH4: &str = include_str!("../../../../assets/posts/mach4.cps");
const GRBLHAL: &str = include_str!("../../../../assets/posts/grblhal.cps");

const TORMACH_MCH: &str = include_str!("../../../../assets/machines/tormach-770mx.mch");
const VMC_MCH: &str = include_str!("../../../../assets/machines/3axis-vmc.mch");

const STREAM: &str = "PARAM SpindleSpeed 3000\nTOOL 1 ENDMILL\nPARAM ClearancePlane 25.0\nPARAM RetractPlane 10.0\nSECTION\nRapid 0 0 10000\nENDSECTION\n";

#[test]
fn tormach_record_video_emits_m301_after_header_and_m303_m302_before_m30() {
    let mch = parse_mch(TORMACH_MCH).expect("machine");
    let m = machine::mirror(&mch);

    let baseline = engine::run(TORMACH, &m, STREAM).expect("baseline").program;
    // Off (even with photoAtEnd on): byte-identical to baseline.
    let off = engine::run_with(TORMACH, &m, STREAM, &json!({ "recordVideo": false, "photoAtEnd": true }))
        .expect("off")
        .program;
    assert_eq!(off, baseline, "recordVideo off must stay byte-identical");

    // On without photoAtEnd: M301 after header (before first T1 M6), M302 right before M30.
    let video = engine::run_with(TORMACH, &m, STREAM, &json!({ "recordVideo": true }))
        .expect("video")
        .program;
    let lines: Vec<_> = video.lines().collect();
    let m301 = lines.iter().position(|l| *l == "M301").expect("M301");
    let m6 = lines.iter().position(|l| *l == "T1 M6").expect("T1 M6");
    let g64 = lines.iter().position(|l| l.starts_with("G64")).expect("header G64");
    assert!(g64 < m301 && m301 < m6, "M301 must follow header and precede T1 M6:\n{video}");
    let m30 = lines.iter().position(|l| *l == "M30").expect("M30");
    assert_eq!(lines[m30 - 1], "M302", "M302 must immediately precede M30:\n{video}");
    assert!(!lines.contains(&"M303"), "M303 not emitted when photoAtEnd is off:\n{video}");

    // On with photoAtEnd: M303 then M302 right before M30.
    let photo = engine::run_with(TORMACH, &m, STREAM, &json!({ "recordVideo": true, "photoAtEnd": true }))
        .expect("photo")
        .program;
    let plines: Vec<_> = photo.lines().collect();
    let pm30 = plines.iter().position(|l| *l == "M30").expect("M30");
    assert_eq!(plines[pm30 - 2], "M303", "M303 before M302:\n{photo}");
    assert_eq!(plines[pm30 - 1], "M302", "M302 before M30:\n{photo}");
}

#[test]
fn start_and_end_lines_emit_verbatim_across_posts_and_refuse_motion_words() {
    let vmc = machine::mirror(&parse_mch(VMC_MCH).expect("vmc"));
    let tormach_m = machine::mirror(&parse_mch(TORMACH_MCH).expect("tormach"));

    for (name, cps, m, extra) in [
        ("tormach", TORMACH, &tormach_m, json!({})),
        ("linuxcnc", LINUXCNC, &vmc, json!({ "retractMode": "g28" })),
        ("fanuc", FANUC, &vmc, json!({})),
        ("haas", HAAS, &vmc, json!({})),
        ("mach3", MACH3, &vmc, json!({})),
        ("mach4", MACH4, &vmc, json!({})),
        ("grblhal", GRBLHAL, &vmc, json!({})),
    ] {
        let schema = declared_options(cps).expect("declared options");
        for key in ["programStartLines", "programEndLines"] {
            let opt = schema.iter().find(|o| o.key == key).unwrap_or_else(|| panic!("{name}: missing {key}"));
            assert_eq!(opt.kind, OptionKind::String, "{name}.{key}");
        }

        let mut opts = extra.as_object().expect("obj").clone();
        opts.insert("programStartLines".into(), json!("M301\n(COMMENT WITH G0 X10 INSIDE)"));
        opts.insert("programEndLines".into(), json!("M303\nM302"));
        let out = engine::run_with(cps, m, STREAM, &serde_json::Value::Object(opts))
            .unwrap_or_else(|e| panic!("{name} valid lines failed: {e}"));
        let prog = out.program;
        assert!(prog.contains("M301\n(COMMENT WITH G0 X10 INSIDE)\n"), "{name}:\n{prog}");
        assert!(prog.contains("M303\nM302\nM30\n"), "{name}:\n{prog}");

        // Forbidden tracked machine-state words must be refused.
        for bad in ["G0 X10", "G1 Z-1", "X12.5", "G54", "G90", "G20", "G17", "G43 H1", "T2", "M6", "S1000", "M3", "M5"] {
            let mut bad_start = extra.as_object().expect("obj").clone();
            bad_start.insert("programStartLines".into(), json!(bad));
            let err = engine::run_with(cps, m, STREAM, &serde_json::Value::Object(bad_start))
                .expect_err(&format!("{name}: start '{bad}' must refuse"));
            assert!(err.to_string().contains("Program start lines refuses"), "{name}/{bad}: {err}");

            let mut bad_end = extra.as_object().expect("obj").clone();
            bad_end.insert("programEndLines".into(), json!(bad));
            let err = engine::run_with(cps, m, STREAM, &serde_json::Value::Object(bad_end))
                .expect_err(&format!("{name}: end '{bad}' must refuse"));
            assert!(err.to_string().contains("Program end lines refuses"), "{name}/{bad}: {err}");
        }
    }

    let tschema = declared_options(TORMACH).expect("tormach schema");
    assert!(tschema.iter().any(|o| o.key == "recordVideo" && o.kind == OptionKind::Boolean));
    assert!(tschema.iter().any(|o| o.key == "photoAtEnd" && o.kind == OptionKind::Boolean));
}
