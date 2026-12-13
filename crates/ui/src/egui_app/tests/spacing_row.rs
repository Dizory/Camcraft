//! #6371: the 3D Finish Parallel page says where its line spacing
//! comes from: the cusp height (Auto) or the stated stepover (an
//! override). Provenance: our own regression pins over the mill3d
//! page's draft params; no vendor material consulted.

use super::*;
use crate::egui_app::finish3d_spacing_row::spacing_note;
use camcraft_app::finishing3d::FinishPattern;

const MM: Unit = Unit::Millimeters;

fn page() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    rack(&mut h.state_mut().state, &["BN-0600"]);
    crate::actions::add_operation(&mut h.state_mut().state, camcraft_app::operation::OpType::Finish3D as usize);
    h.state_mut().state.op_tab = 2; // Passes
    h.run_steps(2);
    h
}

fn stage(h: &mut Harness<'static, ShellUi>, pat: FinishPattern, step: Option<f64>) {
    if let OpParams::Finish3D { pattern, stepover, .. } = &mut h.state_mut().state.op_ui.params {
        *pattern = pat;
        *stepover = step;
    }
    h.run();
}

#[test]
fn auto_spacing_names_the_cusp_height_and_the_scallop_figure() {
    // R3 ball, cusp 0.05: sqrt(8 * 3 * 0.05) = 1.095 mm on flat ground.
    let n = spacing_note(MM, FinishPattern::Parallel, None, Some(6.0), 0.05).expect("a note");
    assert!(n.contains("from the cusp height 0.050 mm"), "{n}");
    assert!(n.contains("1.095 mm"), "{n}");
    assert!(!n.contains("your stepover"), "{n}");
}

#[test]
fn a_stated_stepover_is_named_as_the_override() {
    let n = spacing_note(MM, FinishPattern::Parallel, Some(0.4), Some(6.0), 0.05).expect("a note");
    assert!(n.contains("your stepover, 0.400 mm"), "{n}");
    assert!(!n.contains("scallop law"), "an override does not read the cusp height: {n}");
}

#[test]
fn inches_show_inch_figures() {
    let n = spacing_note(Unit::Inches, FinishPattern::Parallel, Some(25.4), Some(6.0), 0.05).expect("a note");
    assert!(n.contains(" in"), "{n}");
    assert!(!n.contains(" mm"), "{n}");
}

#[test]
fn a_bad_tool_or_cusp_height_shows_no_figure() {
    for (d, cusp) in [(None, 0.05), (Some(0.0), 0.05), (Some(6.0), 0.0), (Some(6.0), f64::NAN)] {
        let n = spacing_note(MM, FinishPattern::Parallel, None, d, cusp).expect("a note");
        assert!(n.contains("not valid"), "{d:?} {cusp}: {n}");
        assert!(n.contains("refused"), "{n}");
    }
}

#[test]
fn only_parallel_has_the_note() {
    for pat in [FinishPattern::Waterline, FinishPattern::Scallop, FinishPattern::Geodesic, FinishPattern::Flow] {
        assert!(spacing_note(MM, pat, None, Some(6.0), 0.05).is_none(), "{pat:?}");
    }
}

#[test]
fn the_page_note_follows_the_pattern_and_the_override() {
    let mut h = page();
    stage(&mut h, FinishPattern::Parallel, None);
    assert!(h.query_by_label_contains("Spacing: from the cusp height").is_some(), "auto on Parallel");
    stage(&mut h, FinishPattern::Parallel, Some(0.4));
    assert!(h.query_by_label_contains("Spacing: your stepover").is_some(), "override on Parallel");
    assert!(h.query_by_label_contains("Spacing: from the cusp height").is_none());
    // Switch to a pattern with its own law and back: the note goes and returns.
    stage(&mut h, FinishPattern::Geodesic, Some(0.4));
    assert!(h.query_by_label_contains("Spacing:").is_none(), "Geodesic has no Parallel note");
    stage(&mut h, FinishPattern::Parallel, Some(0.4));
    assert!(h.query_by_label_contains("Spacing: your stepover").is_some(), "back on Parallel");
}

#[test]
fn a_saved_override_restores_after_save_and_reopen() {
    let mut h = page();
    stage(&mut h, FinishPattern::Parallel, Some(0.4));
    h.get_by_label("Apply").scroll_to_me();
    h.run();
    h.get_by_label("Apply").click();
    h.run();
    let text = camcraft_app::project::save_text(&h.state().state.world).expect("save");
    let world = camcraft_app::world::new_world();
    camcraft_app::project::open(&world, &text).expect("reopen");
    let op = model::find_by_name(&world, "3D Finish1").and_then(|e| model::operation_of(&world, &e)).expect("the op");
    let OpParams::Finish3D { pattern, stepover, tolerance, .. } = op.params else { panic!("kind drift") };
    assert_eq!((pattern, stepover), (FinishPattern::Parallel, Some(0.4)));
    let n = spacing_note(MM, pattern, stepover, Some(6.0), tolerance).expect("a note");
    assert!(n.contains("your stepover, 0.400 mm"), "{n}");
}
