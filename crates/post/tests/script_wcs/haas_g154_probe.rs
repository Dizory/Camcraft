//! #1979: a Haas probe result measured in a G154 work offset reads that
//! offset's own registers. G54-G59 keep #5221 + 20 x (n - 1); G154 P1-P99
//! read #14001 + 20 x (P - 1) (+1 Y, +2 Z), so the G10 write that moves the
//! target offset starts from the offset the probe really measured in.
//! The write itself stays `G10 L2 P1..P6`: a probe operation sets G54-G59.
//!
//! Provenance: Haas Mill Operator's Manual 96-8000 rev Y (December 2009,
//! public, haascnc.com): macro variables p. 94-95 (`#14001-#14006 G154 P1`
//! ... `#15961-#15966 G154 P99`), G154 p. 188, G10 p. 137-138.
//!
//! Gate map (#1979): covers assets/posts/haas.cps (offsetVar, onProbeResult).

use camcraft_post::post::engine;
use serde_json::{json, Value};

const HAAS: &str = include_str!("../../../../assets/posts/haas.cps");
/// The recorded probe stream (bore probe, FOUND SET 1 = write G55).
const PROBE: &str = include_str!("../recorded/streams/probe.cnc");
const AT_G54: &str = "PARAM WorkOffset 1.000000\n";

/// The probe stream measured in 1-based work offset `n`.
fn at(n: u32) -> String {
    assert!(PROBE.contains(AT_G54), "the recorded stream measures in G54");
    PROBE.replace(AT_G54, &format!("PARAM WorkOffset {n}\n"))
}

fn post(n: u32, options: &Value) -> engine::PostOutput {
    engine::run_with(HAAS, &Value::Null, &at(n), options).unwrap_or_else(|e| panic!("offset {n}: {e}"))
}

/// The one `G10` line of a program.
fn g10(program: &str) -> &str {
    let lines: Vec<&str> = program.lines().filter(|l| l.starts_with("G10 ")).collect();
    assert_eq!(lines.len(), 1, "{program}");
    lines[0]
}

/// Every range end: G54, G59, then G154 P1, P2, P20 (G129's twin), P21 and
/// P99, each with the X / Y registers the manual's table gives.
#[test]
fn each_offset_range_reads_its_own_registers() {
    for (n, word, x) in [
        (1, "G54", 5221),
        (6, "G59", 5321),
        (7, "G154 P1", 14001),
        (8, "G154 P2", 14021),
        (26, "G154 P20", 14381),
        (27, "G154 P21", 14401),
        (105, "G154 P99", 15961),
    ] {
        let out = post(n, &Value::Null);
        assert!(out.warnings.is_empty(), "offset {n}: {:?}", out.warnings);
        assert!(out.program.lines().any(|l| l == word || l.split_whitespace().any(|w| w == word)), "offset {n} selects {word}:\n{}", out.program);
        let want = format!("G10 L2 P2 X[#{x}+#190] Y[#{}+#191]", x + 1);
        assert_eq!(g10(&out.program), want, "offset {n}");
    }
}

/// A G154 program reads no G54-G59 register and selects no G54-G59 word:
/// nothing falls back to G54.
#[test]
fn a_g154_probe_never_reads_a_g54_register() {
    for n in [7, 25, 105] {
        let out = post(n, &Value::Null);
        for r in 0..6 {
            for axis in 0..3 {
                let v = format!("#{}", 5221 + 20 * r + axis);
                assert!(!out.program.contains(&v), "offset {n} reads {v}:\n{}", out.program);
            }
        }
        assert!(!out.program.lines().any(|l| l.split_whitespace().any(|w| ["G54", "G55", "G56", "G57", "G58", "G59"].contains(&w))), "{}", out.program);
    }
}

/// Only the offset's own words differ from the G54 program: the
/// operation title, the selection word (its own line for G154) and the
/// G10 registers.
#[test]
fn only_the_offset_lines_change() {
    let g54 = post(1, &Value::Null).program;
    let p19 = post(25, &Value::Null).program;
    let a: Vec<String> = g54.lines().filter(|l| !l.starts_with("G10 ")).map(|l| l.replace(" - G54)", " - OFFSET)").replace(" G54", "")).collect();
    let b: Vec<String> = p19.lines().filter(|l| *l != "G154 P19" && !l.starts_with("G10 ")).map(|l| l.replace(" - G154 P19)", " - OFFSET)")).collect();
    assert_eq!(a, b, "G54:\n{g54}\nG154 P19:\n{p19}");
    assert_eq!(g10(&p19), "G10 L2 P2 X[#14361+#190] Y[#14362+#191]");
}

/// Inch programs read the same registers: the offset register numbers do
/// not depend on the unit.
#[test]
fn inch_and_mm_read_the_same_registers() {
    let mm = post(25, &json!({ "Units": "mm" }));
    let inch = post(25, &json!({ "Units": "inch" }));
    assert!(mm.program.contains("G21") && inch.program.contains("G20"), "{}\n{}", mm.program, inch.program);
    assert_eq!(g10(&mm.program), g10(&inch.program));
    assert_eq!(g10(&inch.program), "G10 L2 P2 X[#14361+#190] Y[#14362+#191]");
}

/// One past P99 is refused by name: the engine's counted warning, which
/// blocks the post (the app writes no program while a warning stands).
#[test]
fn one_past_g154_p99_is_refused() {
    let out = engine::run(HAAS, &Value::Null, &at(106)).expect("the engine runs");
    assert!(
        out.warnings.iter().any(|w| w.contains("uses work offset 106") && w.contains("1-105")),
        "{:?}",
        out.warnings
    );
}
