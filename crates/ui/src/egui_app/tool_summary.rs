//! #3930 (U4b of #3663): a saved tool's Properties page is a summary. It
//! shows what the tool is - the type, the sizes, the holder, the speeds,
//! the material group and the tool number - as read-only rows, and one
//! door, "Edit in tool library", that opens the tool library window on
//! the tool. The window edits each of these (its Tool, Recipes and
//! Details tabs and its Body section), so Properties no longer has a
//! second draft of them to Apply.
//! #7414: the door opens the window on the tool's Tool tab, and each
//! geometry row has its own Edit button, which opens that tab with the
//! row's field in focus (the find-a-field request of #6443). The tool shape
//! window's Profile tab names the same place ([`numbers_note`]).
//! Provenance: our own read-only page over the tool draft; no HSMWorks
//! material involved.

use egui::Ui;

use camcraft_app::tools::ToolKind;
use camcraft_app::units::{self, Unit};

use super::layout::prop_row;
use crate::state::{State, ToolEditorTab};

/// The button that opens the tool library window on the tool.
pub(crate) const EDIT_IN_LIBRARY: &str = "Edit in tool library";
/// #7414: a geometry row's button; its accessible name adds the row's label.
pub(crate) const EDIT: &str = "Edit";
/// #7414: the Profile tab's line on where the tool's numbers are edited,
/// and its button.
pub(crate) const NUMBERS_NOTE: &str = "Diameter, flute length and shank are edited on the tool library's Tool tab.";
pub(crate) const OPEN_TOOL_TAB: &str = "Open Tool tab";

/// The door to the window: opens it (or keeps it open) on `name`, on its
/// Tool tab (#7414). The Properties subject and the document selection do
/// not change.
pub(super) fn edit_button(ui: &mut Ui, state: &mut State, name: &str) {
    if ui
        .button(EDIT_IN_LIBRARY)
        .on_hover_text("open this tool in the tool library window: its geometry, holder, body, recipes and details")
        .clicked()
    {
        open_numbers(state, name, None);
    }
}

/// #7414: open `name` in the tool library window on its Tool tab, where
/// its numbers are, whatever tab the window showed last; with `field`, the
/// Tool tab focuses the row of that label when it draws it.
pub(crate) fn open_numbers(state: &mut State, name: &str, field: Option<&'static str>) {
    state.open_tool_in_library(name);
    if let Some(editor) = state.tool_library.as_mut().and_then(|v| v.editor.as_mut()) {
        editor.face.tab = ToolEditorTab::Tool;
        editor.focus = field;
    }
}

/// #7414: the tool shape window's line under the Profile tab row: the
/// tool's numbers are on the tool library's Tool tab, with the button
/// that opens them. Only a saved tool is in the library.
pub(super) fn numbers_note(ui: &mut Ui, state: &mut State, exists: bool) {
    if !exists {
        return;
    }
    let mut open = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(NUMBERS_NOTE);
        open = ui.button(OPEN_TOOL_TAB).on_hover_text("open this tool in the tool library window on its Tool tab").clicked();
    });
    if open {
        let name = state.tool_ui.name.clone();
        open_numbers(state, &name, None);
    }
}

/// The read-only rows of the tool draft (synced from the document). A
/// geometry row's Edit button gives the label of the Tool tab's row that
/// edits it (#7414); the caller opens the window there.
pub(super) fn rows(ui: &mut Ui, state: &State) -> Option<&'static str> {
    let u = state.units();
    let t = &state.tool_ui;
    let kind = t.tool_kind();
    let l = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    let mut edit = None;
    row(ui, "Type", super::tool_settings_grid::kind_name(t.kind));
    match kind {
        ToolKind::Electrode => {
            edit_row(ui, "Electrode X size", &l(t.diameter), "Electrode X size", &mut edit);
            edit_row(ui, "Electrode Y size", &l(t.width), "Electrode Y size", &mut edit);
        }
        ToolKind::Torch | ToolKind::Waterjet => edit_row(ui, "Kerf width", &l(t.diameter), "Kerf width", &mut edit),
        ToolKind::Wire => edit_row(ui, "Wire diameter", &l(t.diameter), "Wire diameter", &mut edit),
        _ => edit_row(ui, "Diameter", &l(t.diameter), "Diameter", &mut edit),
    }
    if kind == ToolKind::BallNose {
        // #263: a ball's corner is its ball, half the diameter: the
        // diameter is the field that edits it.
        edit_row(ui, "Corner radius", &l(t.diameter * 0.5), "Diameter", &mut edit);
    } else if reads_corner(kind) {
        edit_row(ui, "Corner radius", &l(t.corner_r), "Corner radius", &mut edit);
    }
    edit_row(ui, "Flute length", &l(t.flute_len), "Flute length", &mut edit);
    edit_row(ui, "Shank diameter", &l(t.shank_d), "Shank diameter", &mut edit);
    edit_row(ui, "Shank length", &l(t.shank_len), "Shank length", &mut edit);
    edit_row(ui, "Holder", &holder(state, u), super::tool_holder_picker::HOLDER, &mut edit);
    if !matches!(kind, ToolKind::Torch | ToolKind::Waterjet | ToolKind::Electrode | ToolKind::Wire) {
        row(ui, "Spindle rpm", &format!("{:.0}", t.rpm));
    }
    row(ui, "Feed", &format!("{} {}", units::len(t.feed, u, 1), u.feed_suffix()));
    if !t.material_group.is_empty() {
        row(ui, "Material group", &t.material_group);
    }
    row(ui, "Tool number", &t.number.to_string());
    edit
}

fn row(ui: &mut Ui, label: &str, value: &str) {
    prop_row(ui, label, |ui| ui.label(value));
}

/// #7414: a row with its Edit button; a click gives `field`, the label of
/// the Tool tab's row that edits the value. The button's accessible name
/// is "Edit <label>", so each row's button has its own name.
fn edit_row(ui: &mut Ui, label: &'static str, value: &str, field: &'static str, edit: &mut Option<&'static str>) {
    prop_row(ui, label, |ui| {
        let r = ui.small_button(EDIT).on_hover_text("open this field on the tool library's Tool tab");
        if super::fields::named(r, &format!("{EDIT} {label}")).clicked() {
            *edit = Some(field);
        }
        // The value takes the room left and elides (its hover shows it
        // whole), so the button never widens the page past the pane.
        ui.add(egui::Label::new(value).truncate());
    });
}

/// The kinds that read a typed corner radius (the grid's rule).
fn reads_corner(kind: ToolKind) -> bool {
    !matches!(
        kind,
        ToolKind::Tap
            | ToolKind::Torch
            | ToolKind::Waterjet
            | ToolKind::Electrode
            | ToolKind::Wire
            | ToolKind::ThreadMill
            | ToolKind::ThreadMillSingle
            | ToolKind::TSlot
            | ToolKind::Keyseat
            | ToolKind::Lollipop
            | ToolKind::FormMill
    )
}

/// One line on the holder the collision checks read.
fn holder(state: &State, u: Unit) -> String {
    let l = |v: f64| units::len(v, u, 1);
    if let Some((entry, ..)) = state.editor_library_holder() {
        return format!("library holder {entry}");
    }
    match state.editor_tool_body() {
        Some(b) if b.machine_default => "the machine's default holder".to_owned(),
        Some(b) if b.spun.is_some() => "a drawn holder outline".to_owned(),
        Some(b) => format!("body {}", b.source),
        None => {
            let t = &state.tool_ui;
            format!("holder cylinder Ø{} × {} {}", l(t.holder_d), l(t.holder_len), u.suffix())
        }
    }
}
