//! Pick bodies and their roles before importing a SolidCraft design (#10107).
//! Provenance: CamCraft form controls on the shared kit dialog.

use camcraft_app::commands::solidcraft_selection::Role;
use egui::{Context, Id, TextEdit, Ui};
use solidcraft_ui_kit::Action;

use super::layout::{self, Look, Seg};
use crate::state::solidcraft::{Chooser, Row};
use crate::state::{CommandKind, State};

const PER_PAGE: usize = 8;

pub(crate) fn window(ctx: &Context, state: &mut State) {
    let Some(choice) = state.solidcraft_choice_mut() else {
        return;
    };
    let selected = choice.rows.iter().filter(|row| row.checked).count();
    let stocks = choice
        .rows
        .iter()
        .filter(|row| row.checked && row.role == Role::Stock)
        .count();
    let valid = selected > 0 && stocks <= 1;
    let (closed, answer) = super::kit_window::dialog(
        ctx,
        Id::unique("solidcraft-chooser"),
        ("folder", "Choose SolidCraft bodies"),
        580.0,
        ("Import selected", "Cancel", None),
        valid,
        |ui| {
            ui.set_max_width(580.0);
            layout::list_row_truncated(ui, &choice.file).on_hover_text(&choice.file);
            layout::note(
                ui,
                "Each body becomes an independent copy. Changes to the SolidCraft file will not update these models.",
            );
            toolbar(ui, choice, selected);
            if let Some(message) = &choice.error {
                layout::list_row_wrapped(ui, message.as_str());
            }
            if stocks > 1 {
                layout::list_row_wrapped(ui, "Choose only one stock body.");
            } else if stocks == 1 {
                layout::list_row_wrapped(
                    ui,
                    "The selected blank replaces the setup’s stock and is used only as raw stock.",
                );
            }
            if choice.matching.is_empty() {
                layout::note(ui, "No bodies match this search.");
            }
            for &i in choice
                .matching
                .iter()
                .skip(choice.page * PER_PAGE)
                .take(PER_PAGE)
            {
                ui.separator();
                ui.push_id(i, |ui| {
                    if body(ui, &mut choice.rows[i]) {
                        choice.error = None;
                    }
                });
            }
        },
    );
    if closed || answer == Action::Cancel {
        state
            .pending
            .push_back(CommandKind::ResolveSolidcraft(false));
    } else if answer == Action::Ok && valid {
        state
            .pending
            .push_back(CommandKind::ResolveSolidcraft(true));
    }
}

fn toolbar(ui: &mut Ui, choice: &mut Chooser, selected: usize) {
    let setup = choice.setup.as_deref().unwrap_or("First setup");
    layout::list_row_wrapped(
        ui,
        format!("{selected} of {} selected  ·  {setup}", choice.rows.len()),
    );
    ui.horizontal_wrapped(|ui| {
        let search = TextEdit::singleline(&mut choice.filter)
            .hint_text("Find body or component")
            .desired_width(218.0);
        if layout::text_field(ui, search).changed() {
            choice.filter_changed();
        }
        let all = if choice.filter.trim().is_empty() {
            "Select all"
        } else {
            "Select matches"
        };
        if layout::small_button_enabled(ui, !choice.matching.is_empty(), all).clicked() {
            for &i in &choice.matching {
                choice.rows[i].checked = true;
            }
            choice.error = None;
        }
        if layout::small_button_enabled(ui, selected > 0, "Clear selection").clicked() {
            for row in &mut choice.rows {
                row.checked = false;
            }
            choice.error = None;
        }
    });
    let pages = choice.matching.len().div_ceil(PER_PAGE);
    if pages > 1 {
        ui.horizontal(|ui| {
            if layout::small_button_enabled(ui, choice.page > 0, "Previous").clicked() {
                choice.page = choice.page.saturating_sub(1);
            }
            layout::list_row(ui, format!("Page {} of {pages}", choice.page + 1));
            if layout::small_button_enabled(ui, choice.page + 1 < pages, "Next").clicked() {
                choice.page += 1;
            }
        });
    }
}

fn body(ui: &mut Ui, row: &mut Row) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        changed |= layout::checkbox(ui, &mut row.checked, row.title.as_str()).changed();
        if row.hidden {
            layout::note(ui, "Hidden in SolidCraft");
        }
    });
    layout::note(ui, &row.placement).on_hover_text(&row.axes);
    if row.checked {
        ui.horizontal_wrapped(|ui| {
            let label = layout::list_row(ui, "Name");
            let field = TextEdit::singleline(&mut row.name).desired_width(184.0);
            changed |= layout::text_field(ui, field)
                .labelled_by(label.id)
                .changed();
            let roles = [
                Seg::new(Role::Model, "Model"),
                Seg::new(Role::Stock, "Stock"),
                Seg::new(Role::Fixture, "Fixture"),
            ];
            changed |= layout::kit_segments(ui, "Role", &mut row.role, &roles, Look::Inline);
        });
    }
    changed
}
