//! #7037: the Post dialog never says Ready for a program the post hold
//! refuses, is stale or did not run. Each state is pinned on both tabs,
//! and the verdict is compared with the hold's own reads.
//! Gate map: covers ui::egui_app::post_verdict, ui::egui_app::post_dialog_tabs.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::posting;

use super::operation_state::generate_shallow;
use super::pane_fold::{H, make_stale, seeded};
use super::structural::painted;
use super::*;
use crate::egui_app::post_dialog::PostDialogTab;
use crate::egui_app::post_dialog_tabs::status_word;
use crate::egui_app::post_verdict::{self, Verdict};
use crate::operation_state::Word;

fn open(h: &mut H, tab: PostDialogTab) {
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run_steps(2);
    match h.state_mut().state.post_dialog.as_mut() {
        Some(d) => d.tab = tab,
        None => panic!("the Post dialog is open"),
    }
    h.run_steps(3);
}

fn texts(h: &H) -> Vec<String> {
    painted(h).into_iter().map(|(t, _)| t).collect()
}

fn has(h: &H, t: &str) -> bool {
    texts(h).iter().any(|x| x == t)
}

fn starts(h: &H, t: &str) -> bool {
    texts(h).iter().any(|x| x.starts_with(t))
}

/// The hold's own answer, read from the post's functions.
fn hold_lets_through(h: &H) -> bool {
    let w = &h.state().state.world;
    posting::program_ops(w).is_ok() && posting::verification_gate(w).is_empty()
}

fn verdict(h: &H) -> Verdict {
    post_verdict::read_world(&h.state().state.world)
}

/// The seed's path holds a warning that stops the post: both tabs say
/// failed, and the row says Post refused, never Ready.
#[test]
fn a_refused_program_reads_failed_on_both_tabs_and_no_row_says_ready() {
    let mut h = seeded();
    let Verdict::Failed(lines) = verdict(&h) else { panic!("{:?}", verdict(&h)) };
    assert!(lines.iter().any(|l| l.starts_with("Contour1: ") && l.contains("stop the post")), "{lines:?}");
    open(&mut h, PostDialogTab::Settings);
    assert!(starts(&h, "Verification: failed"), "{:?}", texts(&h));
    h.state_mut().state.post_dialog.as_mut().map(|d| d.tab = PostDialogTab::Operations);
    h.run_steps(3);
    assert!(starts(&h, "Verification: failed"), "{:?}", texts(&h));
    assert!(has(&h, "Post refused"), "{:?}", texts(&h));
    assert!(!has(&h, "Ready"), "{:?}", texts(&h));
}

/// A stale operation: the program was not judged. Not run, Stale, no Ready.
#[test]
fn a_stale_program_reads_not_run_and_the_row_reads_stale() {
    let mut h = seeded();
    make_stale(&mut h);
    assert!(matches!(verdict(&h), Verdict::NotRun(_)), "{:?}", verdict(&h));
    assert!(!hold_lets_through(&h), "the hold refuses it too");
    open(&mut h, PostDialogTab::Operations);
    assert!(has(&h, "Verification: not run"), "{:?}", texts(&h));
    assert!(has(&h, "Stale"), "{:?}", texts(&h));
    assert!(!has(&h, "Ready"), "{:?}", texts(&h));
}

/// An operation with no toolpath: not run, Ungenerated.
#[test]
fn an_ungenerated_program_reads_not_run_and_the_row_reads_ungenerated() {
    let mut h = seeded();
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        let mut path = tp.path.clone();
        path.moves.clear();
        e.entity_view(w).set(camcraft_app::schema::Toolpath::new(path, Vec::new()));
    }
    h.state_mut().state.doc_version += 1;
    assert!(matches!(verdict(&h), Verdict::NotRun(_)), "{:?}", verdict(&h));
    assert!(!hold_lets_through(&h));
    open(&mut h, PostDialogTab::Settings);
    assert!(has(&h, "Verification: not run"), "{:?}", texts(&h));
    h.state_mut().state.post_dialog.as_mut().map(|d| d.tab = PostDialogTab::Operations);
    h.run_steps(3);
    assert!(has(&h, "Ungenerated"), "{:?}", texts(&h));
    assert!(!has(&h, "Ready"), "{:?}", texts(&h));
}

/// After a corrected job: the verdict follows the hold, and Ready shows
/// only while it lets the program through.
#[test]
fn a_corrected_program_reads_passed_exactly_when_the_hold_lets_it_through() {
    let mut h = seeded();
    generate_shallow(&mut h);
    let v = verdict(&h);
    assert_eq!(v.passed(), hold_lets_through(&h), "the dialog and the hold agree: {v:?}");
    open(&mut h, PostDialogTab::Operations);
    assert_eq!(has(&h, "Ready"), v.passed(), "{:?}", texts(&h));
    assert_eq!(has(&h, "Generated"), !v.passed(), "{:?}", texts(&h));
    assert!(starts(&h, &format!("Verification: {}", v.word())), "{:?}", texts(&h));
}

/// A passed verdict arrives when the gate is clean: pinned on the
/// verdict function with a program the hold lets through.
#[test]
fn the_verdict_is_passed_only_when_the_hold_is_clean() {
    let mut h = seeded();
    generate_shallow(&mut h);
    if hold_lets_through(&h) {
        assert!(verdict(&h).passed(), "{:?}", verdict(&h));
    } else {
        assert!(!verdict(&h).passed(), "{:?}", verdict(&h));
    }
    make_stale(&mut h);
    assert!(!verdict(&h).passed());
}

/// Every word of the cell, per arm: Ready needs a passed program.
#[test]
fn each_status_word_is_pinned() {
    let arms = [
        (Word::Never, "Ungenerated", "Ungenerated"),
        (Word::Stale, "Stale", "Stale"),
        (Word::Failed, "Failed", "Failed"),
        (Word::Blocked, "Blocked", "Blocked"),
        (Word::PostRefused, "Post refused", "Post refused"),
        (Word::Incomplete, "Incomplete", "Incomplete"),
        (Word::Review, "Generated", "Ready"),
        (Word::UpToDate, "Generated", "Ready"),
    ];
    for (word, unchecked, passed) in arms {
        assert_eq!(status_word(false, word, false), unchecked, "{word:?} before a pass");
        assert_eq!(status_word(false, word, true), passed, "{word:?} after a pass");
        assert_eq!(status_word(true, word, true), "Suppressed", "{word:?} suppressed");
    }
}
