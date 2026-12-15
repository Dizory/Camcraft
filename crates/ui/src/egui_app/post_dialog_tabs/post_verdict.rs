//! #7037: the Post dialog's one verification line, read from the same
//! sources the post hold reads, so the dialog never says "Ready" for a
//! program the post refuses. The verdict is `posting::program_ops` (the
//! freshness and tool laws), `posting::verification_report` (the gate)
//! and the per-operation state (`OperationState`, the word of the Browser
//! and the Issues card). It only reports: the hold decides alone and
//! this module never lifts it. One reading serves both tabs and is kept
//! while the Checks rows' key (`checks_cache::Key`) is unchanged, so a
//! still frame runs no stock simulation (the frame-cost rule).
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::{model, posting, program_entry};
use egui::{RichText, Ui};
use flecs_ecs::prelude::World;

use crate::egui_app::colorvision::text_inks;
use crate::egui_app::issues_card::checks_cache::Key;
use crate::operation_state::{OperationState, Word};
use crate::state::State;

/// How many refusal lines the line lists before "and N more".
const SHOWN: usize = 4;

/// What the post would do with the program as it stands now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// The hold lets the program through. `note` is the gate's not-judged
    /// line, said beside the word, never dropped.
    Passed { note: Option<String> },
    /// The program was not judged: an operation has no current toolpath.
    NotRun(String),
    /// The hold refuses. Each line names its cause.
    Failed(Vec<String>),
}

impl Verdict {
    /// The word of the line.
    pub(crate) fn word(&self) -> &'static str {
        match self {
            Verdict::Passed { .. } => "passed",
            Verdict::NotRun(_) => "not run",
            Verdict::Failed(_) => "failed",
        }
    }

    /// Only a passed verdict lets an operation row say Ready.
    pub(crate) fn passed(&self) -> bool {
        matches!(self, Verdict::Passed { .. })
    }
}

/// The verdict of the program in `w`, by the post's own reads.
pub(crate) fn read_world(w: &World) -> Verdict {
    let mut lines = Vec::new();
    let mut unjudged = false;
    for (name, e) in program_entry::sequence(w) {
        if !model::is_operation(w, &e) || program_entry::is_entry(w, &e) || camcraft_app::active_program::is_suppressed(w, &e) {
            continue;
        }
        let st = OperationState::of(w, &e);
        match st.word {
            Word::PostRefused => lines.push(format!("{name}: {}", st.refusal_line().unwrap_or_default())),
            Word::Failed => lines.push(format!("{name}: its last generation failed ({})", st.failure.unwrap_or_default())),
            Word::Blocked => lines.push(format!("{name}: {}", st.blocked.unwrap_or_default())),
            Word::Never | Word::Stale => unjudged = true,
            Word::Incomplete | Word::Review | Word::UpToDate => {}
        }
    }
    let mut refused_by_freshness = None;
    let mut note = None;
    match posting::program_ops(w) {
        Err(why) => {
            if !lines.iter().any(|l| l.contains(&why)) {
                refused_by_freshness = Some(why);
            }
        }
        Ok(_) => {
            let report = posting::verification_report(w);
            lines.extend(report.problems);
            note = report.not_judged;
        }
    }
    match refused_by_freshness {
        Some(why) if lines.is_empty() && unjudged => Verdict::NotRun(why),
        Some(why) => {
            lines.push(why);
            Verdict::Failed(lines)
        }
        None if lines.is_empty() => Verdict::Passed { note },
        None => Verdict::Failed(lines),
    }
}

/// The verdict and the inputs it was read at.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cache(Option<(Key, Verdict)>);

impl Cache {
    /// The verdict, read again only when the Checks rows' inputs changed.
    pub(crate) fn read(&mut self, state: &State) -> Verdict {
        let key = Key::of(state);
        match &self.0 {
            Some((k, v)) if *k == key => v.clone(),
            _ => {
                let _span = crate::frame_cost::span("post_verdict");
                let v = read_world(&state.world);
                self.0 = Some((key, v.clone()));
                v
            }
        }
    }
}

/// The line, on both tabs: the word, then each cause in full words.
pub(crate) fn show(ui: &mut Ui, state: &State, v: &Verdict) {
    let inks = text_inks(ui, &state.world);
    match v {
        Verdict::Passed { note } => {
            ui.label(RichText::new(format!("Verification: {}", v.word())).strong());
            if let Some(n) = note {
                ui.colored_label(inks.warn, n);
            }
        }
        Verdict::NotRun(why) => {
            ui.label(RichText::new(format!("Verification: {}", v.word())).strong().color(inks.warn));
            ui.colored_label(inks.warn, why);
        }
        Verdict::Failed(lines) => {
            ui.label(RichText::new(format!("Verification: {} - the post refuses this program", v.word())).strong().color(inks.error));
            for l in lines.iter().take(SHOWN) {
                ui.colored_label(inks.error, l);
            }
            if lines.len() > SHOWN {
                ui.colored_label(inks.error, format!("and {} more", lines.len() - SHOWN));
            }
        }
    }
    ui.separator();
}
