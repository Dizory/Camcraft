//! Example consumer (CamCraftLabs#10, the fold-in form of CamCraftLabs#7): lints CamCraft's own
//! posted goldens through the public API only, with the Fanuc 0i-F mill rule set.
//!
//! The goldens are at `crates/app/tests/golden/nc`, which is `../app/tests/golden/nc` from this
//! crate. Folded in from CamCraftLabs crates/camcraft-nclint (#6873): in CamCraft the directory
//! always exists, so its absence is a failure (the Labs form skipped the tests outside CamCraft).

use std::path::PathBuf;

use camcraft_nclint::{RuleSet, Severity, lint};

fn golden_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app/tests/golden/nc");
    assert!(
        dir.is_dir(),
        "the CamCraft goldens {} are missing",
        dir.display()
    );
    Some(dir)
}

/// The top-level goldens: posted by CamCraft's default Fanuc mill post.
fn fanuc_goldens(dir: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        // `synth_<post>.nc` goldens belong to other posts, except the Fanuc one.
        let fanuc = name
            .as_deref()
            .is_some_and(|n| n == "synth_fanuc.nc" || !n.starts_with("synth_"));
        if fanuc && path.extension().is_some_and(|x| x == "nc") && path.is_file() {
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            out.push((
                path.file_name().unwrap().to_string_lossy().into_owned(),
                text,
            ));
        }
    }
    out.sort();
    out
}

#[test]
fn fanuc_goldens_have_no_error_findings() {
    let Some(dir) = golden_dir() else { return };
    let rules = RuleSet::builtin("fanuc-0if-mc").unwrap_or_else(|e| panic!("{e}"));
    let goldens = fanuc_goldens(&dir);
    assert!(goldens.len() >= 5, "only {} goldens", goldens.len());
    for (name, text) in &goldens {
        let errors: Vec<String> = lint(text, &rules)
            .into_iter()
            .filter(|f| f.severity == Severity::Error)
            .map(|f| format!("{name}:{} {} ({} p.{})", f.line, f.rule, f.doc, f.page))
            .collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }
}

#[test]
fn a_seeded_fault_in_a_golden_is_found_with_its_cited_fact() {
    let Some(dir) = golden_dir() else { return };
    let rules = RuleSet::builtin("fanuc-0if-mc").unwrap_or_else(|e| panic!("{e}"));
    let text = std::fs::read_to_string(dir.join("contour_disc_hole.nc"))
        .unwrap_or_else(|e| panic!("contour_disc_hole.nc: {e}"));
    let find = "\nG01 X40. Y-3. Z-2. F500.\n";
    assert!(text.contains(find), "the golden changed: update the anchor");
    let broken = text.replacen(find, "\nG01 X40 Y-3. Z-2. F500.\n", 1);
    let hit = lint(&broken, &rules)
        .into_iter()
        .find(|f| f.rule == "FANUC-0IF-MC-01")
        .unwrap_or_else(|| panic!("FANUC-0IF-MC-01 did not fire"));
    assert_eq!(hit.severity, Severity::Error);
    assert!(hit.line > 1 && broken.lines().nth(hit.line - 1) == Some("G01 X40 Y-3. Z-2. F500."));
    assert!(!hit.doc.is_empty() && hit.page > 0 && !hit.fact.is_empty());
}
