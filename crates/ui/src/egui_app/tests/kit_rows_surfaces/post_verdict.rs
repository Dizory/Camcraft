//! #7037: the Post dialog never says Ready for a program the post hold
//! refuses, is stale or did not run. Each state is pinned on both tabs,
//! and the verdict is compared with the hold's own reads.
//! Gate map: covers ui::egui_app::post_verdict, ui::egui_app::post_dialog_tabs.
//! Provenance: our own tests over our own UI; no HSMWorks material.

use camcraft_app::posting;

use super::super::operation_state::generate_shallow;
use super::super::pane_fold::{H, make_stale, seeded};
use super::super::structural::painted;
use super::super::*;
use crate::egui_app::post_dialog::PostDialogTab;
use crate::egui_app::post_dialog_tabs::status_word;
use crate::egui_app::post_dialog_tabs::post_verdict::{self, Verdict};
use crate::operation_state::Word;

fn to_tab(h: &mut H, tab: PostDialogTab) {
    match h.state_mut().state.post_dialog.as_mut() {
        Some(d) => d.tab = tab,
        None => panic!("the Post dialog is open"),
    }
    h.run_steps(3);
}

fn open(h: &mut H, tab: PostDialogTab) {
    h.state_mut().state.pending.push_back(CommandKind::PostProgramDialog);
    h.run_steps(2);
    to_tab(h, tab);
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

/// The hold's own answer: the post itself, into a temporary file. A
/// refused post writes none; an accepted one is removed again.
fn hold_lets_through(h: &H) -> bool {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("camcraft-7037-{}-{n}.nc", std::process::id()));
    let ok = posting::post_setup(&h.state().state.world, &path).is_ok();
    let _ = std::fs::remove_file(&path);
    ok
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
    to_tab(&mut h, PostDialogTab::Operations);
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
    to_tab(&mut h, PostDialogTab::Operations);
    h.run_steps(3);
    assert!(has(&h, "Ungenerated"), "{:?}", texts(&h));
    assert!(!has(&h, "Ready"), "{:?}", texts(&h));
}

/// After a corrected job: the verdict is passed, the hold agrees, and
/// Ready shows with the passed line on both tabs.
#[test]
fn a_corrected_program_reads_passed_and_its_rows_read_ready() {
    let mut h = seeded();
    generate_shallow(&mut h);
    assert!(matches!(verdict(&h), Verdict::Passed { .. }), "{:?}", verdict(&h));
    assert!(hold_lets_through(&h), "the hold lets the corrected program through");
    open(&mut h, PostDialogTab::Operations);
    assert!(has(&h, "Verification: passed"), "{:?}", texts(&h));
    assert!(has(&h, "Ready"), "{:?}", texts(&h));
    assert!(!has(&h, "Generated"), "{:?}", texts(&h));
    to_tab(&mut h, PostDialogTab::Settings);
    assert!(has(&h, "Verification: passed"), "{:?}", texts(&h));
}

/// A gouge only the program's gate finds, stored on no operation: both
/// tabs say failed with the gate's own text, no row says Post refused or
/// Failed without evidence, and no row says Ready.
#[test]
fn a_gate_refusal_is_a_program_line_and_no_row_says_ready() {
    let mut h = seeded();
    generate_shallow(&mut h);
    {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        let mut path = tp.path.clone();
        for m in &mut path.moves {
            m.from.x += 4.0;
            m.to.x += 4.0;
            if let Some(a) = &mut m.arc {
                a.center.x += 4.0;
            }
        }
        e.entity_view(w).set(camcraft_app::schema::Toolpath::new(path, Vec::new()));
    }
    h.state_mut().state.doc_version += 1;
    let gate = posting::verification_gate(&h.state().state.world);
    let Some(gouge) = gate.iter().find(|p| p.starts_with("gouge:")).cloned() else { panic!("{gate:?}") };
    let Verdict::Failed(lines) = verdict(&h) else { panic!("{:?}", verdict(&h)) };
    assert!(lines.contains(&gouge), "the line is the gate's own text: {lines:?}");
    assert!(!hold_lets_through(&h), "the hold refuses it too");
    open(&mut h, PostDialogTab::Operations);
    assert!(starts(&h, "Verification: failed"), "{:?}", texts(&h));
    assert!(texts(&h).iter().any(|t| t.starts_with("gouge:")), "{:?}", texts(&h));
    assert!(has(&h, "Generated"), "the row claims no check: {:?}", texts(&h));
    assert!(!has(&h, "Ready") && !has(&h, "Post refused"), "{:?}", texts(&h));
}

/// An operation whose last generation failed: the line names it with its
/// own cause, the row says Failed, and the hold refuses.
#[test]
fn a_failed_generation_is_named_on_the_line_and_the_row_reads_failed() {
    const WHY: &str = "Contour1: the test refuses it";
    let mut h = seeded();
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    let err = camcraft_app::commands::CommandError::Machining(WHY.into());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(3);
    let Verdict::Failed(lines) = verdict(&h) else { panic!("{:?}", verdict(&h)) };
    assert!(lines.iter().any(|l| l.starts_with("Contour1: its last generation failed (") && l.contains(WHY)), "{lines:?}");
    assert!(!hold_lets_through(&h));
    open(&mut h, PostDialogTab::Operations);
    assert!(has(&h, "Failed"), "{:?}", texts(&h));
    assert!(starts(&h, "Verification: failed"), "{:?}", texts(&h));
    assert!(!has(&h, "Ready"), "{:?}", texts(&h));
}

/// An operation whose tool is gone: the line names the tool law's reason,
/// the row says Blocked, and the hold refuses.
#[test]
fn a_blocked_operation_is_named_on_the_line_and_the_row_reads_blocked() {
    let mut h = seeded();
    h.state_mut().state.pending.push_back(CommandKind::DeleteByName("EM-0600-4FL".into()));
    h.run_steps(3);
    let Verdict::Failed(lines) = verdict(&h) else { panic!("{:?}", verdict(&h)) };
    assert!(lines.iter().any(|l| l.starts_with("Contour1: ") && l.contains("'EM-0600-4FL' is gone")), "{lines:?}");
    assert!(!hold_lets_through(&h));
    open(&mut h, PostDialogTab::Operations);
    assert!(has(&h, "Blocked"), "{:?}", texts(&h));
    assert!(!has(&h, "Ready"), "{:?}", texts(&h));
}

/// The gate's not-judged line rides beside a passed verdict, never dropped.
#[test]
fn a_passed_verdict_carries_the_gates_not_judged_line() {
    let mut h = seeded();
    generate_shallow(&mut h);
    let gate = posting::verification_report(&h.state().state.world);
    assert!(gate.problems.is_empty(), "{:?}", gate.problems);
    assert_eq!(verdict(&h), Verdict::Passed { note: gate.not_judged.clone() });
    if let Some(note) = gate.not_judged {
        open(&mut h, PostDialogTab::Settings);
        assert!(has(&h, &note), "{:?}", texts(&h));
    }
}

/// The dialog and the hold agree in every state of the seed: a verdict
/// is passed exactly when the hold lets the program through.
#[test]
fn the_verdict_follows_the_hold_in_each_state() {
    let mut h = seeded();
    assert_eq!(verdict(&h).passed(), hold_lets_through(&h), "refused seed");
    assert!(!verdict(&h).passed());
    generate_shallow(&mut h);
    assert_eq!(verdict(&h).passed(), hold_lets_through(&h), "corrected");
    make_stale(&mut h);
    assert_eq!(verdict(&h).passed(), hold_lets_through(&h), "stale");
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
