//! The Machines pane (issue #287, first slice): a dockable, read-only
//! browser of every machine definition the app can name - the shipped
//! library and the document's own `.mch` file - with each machine's
//! grouped properties and its validation, refusal by refusal.
//!
//! Provenance: the workflow is specced from the issue (list, inspect,
//! validate machine configurations); every word and widget here is
//! ours. The catalogue, the sheet and the rules live in the app layer
//! (`camcraft_app::machine::library` / `validate`): this pane only draws
//! what they answer - it reads no file itself.
//!
//! View state only: which row is selected and the cached catalogue are
//! ephemeral like the dock (never a command, never saved). Since #6570 the
//! list, its detail and the actions are the Library page of the Machines
//! window (`machines_window::library`); this file keeps the state, the
//! catalogue's refresh and the words, and the dock's Machines tab draws that
//! same page until it retires.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::Ui;

use camcraft_app::machine::library::{self, MachineEntry, MachineSource};
use camcraft_app::machine::{store, Kind};

use super::library_view::{self, Browse};
use super::machine_file_editor::MachineFileEditor;
use super::machines_window::{Page, library as page, rows};
use crate::state::State;

/// The pane's view state.
#[derive(Default)]
pub struct MachinesPane {
    /// The catalogue as last read; `None` = read it on the next draw.
    /// Shared with the list's cached rows, so a new catalogue is a new `Arc`.
    pub list: Option<Arc<Vec<MachineEntry>>>,
    /// The catalogue of the last read: what `selected` points into when
    /// `list` is dropped for a new read.
    last: Option<Arc<Vec<MachineEntry>>>,
    /// The document's machine path the catalogue was read for - a new
    /// mount re-reads it (the document's file is one of the entries).
    pub listed_for: String,
    /// The selected row, an index into `list`.
    pub selected: Option<usize>,
    /// The user machines folder: `None` = not resolved yet (resolved
    /// once, `store::user_dir`); `Some(None)` = there is none. Tests
    /// point it at a temp folder.
    pub user_dir: Option<Option<PathBuf>>,
    /// The machine file open in the editor, if any.
    pub editor: Option<MachineFileEditor>,
    /// #6570: the search, the source filter, the order and the open groups.
    pub browse: Browse,
    /// #6570: the list's rows, built when an input changes.
    pub rows: rows::Cache,
    /// #6570: the machine whose row the next frame scrolls into view.
    pub reveal: Option<usize>,
    /// #6570: the page that the Machines window shows.
    pub page: Page,
    /// The last machine file that did not open (#6300): its name and the
    /// reason. The pane says only "Cannot open"; the reason is a row of
    /// the Issues card. Dropped on a new pick, a good open and a re-read,
    /// so it holds one entry at most.
    pub open_error: Option<(String, String)>,
    /// #6570: the Machines window - `None` closed, `Some(setup)` open for
    /// that setup (`""` - the implicit context). View state: never a
    /// command, never saved. What the window starts is a command.
    pub window: Option<String>,
}

impl MachinesPane {
    /// Take a catalogue that was just read.
    pub(crate) fn set_list(&mut self, list: Arc<Vec<MachineEntry>>) {
        self.last = Some(Arc::clone(&list));
        self.list = Some(list);
    }
}

/// The kinds "New..." offers, in the menu's order.
pub(crate) const KINDS: [Kind; 8] = [
    Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::Plasma,
    Kind::Waterjet, Kind::Laser, Kind::WireEdm, Kind::SinkerEdm,
];

/// A list row's words: name, then kind, axes and units - unique per
/// entry in practice, and what a test finds the row by.
pub(crate) fn row_label(e: &MachineEntry) -> String {
    let kind = e.kind.map_or("?", |k| k.word());
    let mut axes: String = e.axes.concat();
    axes.push_str(&e.rotaries.concat());
    if axes.is_empty() {
        axes.push('?');
    }
    let mark = if e.is_valid() { "" } else { "  [refused]" };
    let session = session_suffix(&e.source);
    format!("{}  ({kind}, {axes}, {}){session}{mark}", e.name, e.units)
}

pub(super) fn session_suffix(source: &MachineSource) -> &'static str {
    match source {
        MachineSource::File(path) if camcraft_app::session_files::has_machine(path) => " (this session)",
        _ => "",
    }
}

/// The validation heading for an entry.
pub(crate) fn verdict(e: &MachineEntry) -> String {
    match e.refusals.len() {
        0 => "Valid machine".to_owned(),
        1 => "Validation: 1 refusal".to_owned(),
        n => format!("Validation: {n} refusals"),
    }
}

/// Where the machine file dialog ("Load other") starts (#2358): the
/// user machines folder when it exists, else `None` - the dialog's own
/// default.
pub(crate) fn dialog_start(user_dir: Option<&Path>) -> Option<&Path> {
    user_dir.filter(|d| d.is_dir())
}

/// The user machines folder, resolved once (`store::user_dir`) and kept
/// on the pane; tests point it at a temp folder.
pub(crate) fn user_dir(state: &mut State) -> Option<PathBuf> {
    state.machines_pane.user_dir.get_or_insert_with(store::user_dir).clone()
}

/// Make sure the catalogue is current: read once, and again when the
/// document mounts a different machine. The Setup page's library list
/// reads the same catalogue (#2358).
pub(crate) fn refresh(state: &mut State) {
    let (path, _) = camcraft_app::machine::of(&state.world);
    let dir = user_dir(state);
    let p = &mut state.machines_pane;
    if p.list.is_none() || p.listed_for != path {
        let list = Arc::new(library::enumerate_with(&state.world, dir.as_deref()));
        // The new catalogue can hold its machines at other places: the
        // selection follows its machine, or is dropped with it.
        let old = p.list.take().or_else(|| p.last.take());
        let source = p.selected.and_then(|i| old.as_ref()?.get(i)).map(|e| e.source.clone());
        p.selected = source.and_then(|s| list.iter().position(|e| e.source == s));
        p.set_list(list);
        p.listed_for = path;
        p.open_error = None;
    }
}

/// The one word the pane keeps for a machine file that did not open (#6300);
/// the reason is a row of the Issues card (`issues_card::machine_reasons`).
pub(crate) const OPEN_FAILED: &str = "Cannot open - see Issues";

/// The words under a refused machine that cannot be assigned (#6300).
pub(crate) const CANNOT_ASSIGN: &str = "Cannot assign - fails validation";

/// Under a refused machine that is only viewed: its refusals open in the editor.
pub(crate) const VIEWED_HINT: &str = "Edit shows each refusal in Issues";

/// The primary action's label in a document without setups.
pub(crate) const USE_FOR_SETUP: &str = "Use for this setup";

/// The dock's Machines tab: the window's Library page, with its actions in
/// rows under it (the window has them in its footer).
pub(crate) fn draw(ui: &mut Ui, state: &mut State) {
    let editing = state.machines_pane.editor.is_some();
    let t = solidcraft_theme::Tokens::get();
    let line = t.control_height + t.form_gap_y;
    // Two lines of file actions (a narrow pane wraps them), then the primary.
    let foot = t.space_8 + if editing { line } else { 3.0 * line };
    let room = ui.available_rect_before_wrap();
    page::page(ui, state, foot);
    let foot = egui::Rect::from_min_max(egui::pos2(room.left(), (room.bottom() - foot + t.space_8).max(room.top())), room.max);
    library_view::place(ui, "machines-actions", foot, |ui| {
        solidcraft_ui_kit::scope(ui, |ui| {
            if !editing {
                ui.horizontal_wrapped(|ui| page::file_actions(ui, state));
            }
            let (label, ready) = page::gate(state);
            if super::layout::kit_primary(ui, ready, &label).clicked() {
                page::assign(state);
            }
        });
    });
}
