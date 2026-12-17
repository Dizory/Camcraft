//! The WCS-origin-from-pivot rows of a setup's rotary section (#5465):
//! where the setup's WCS origin is from the point its work-turning rotary
//! pivots about (`SetupDef::wcs_from_pivot`, #5455). Not stated is its
//! own state on the page, named in the error colour where the post
//! refuses it; the check box states the figure (it starts at
//! [0, 0, 0], the origin on the pivot, and the page says so) or clears
//! it, and each committed X, Y or Z is one undoable `SetSetupWcsFromPivot`.
//! A figure the command would refuse (not finite, or past
//! `MAX_COORD_MM`) is refused at the field with its reason and never
//! queued. The rows read the stated figure and the machine's axes only:
//! no derived geometry, nothing to cache (the frame-cost rule, #2238).
//! Provenance: our own page law over `camcraft_app::posting::swing_pivot`;
//! no vendor material consulted.

use egui::{Id, RichText, Ui};

use camcraft_app::machine::Machine;
use camcraft_app::posting::swing_pivot;
use camcraft_app::units::{self, Unit};

use crate::state::{CommandKind, State};

use super::fields::numeric::{Field, UNBOUNDED, add};

/// The rows' caption.
pub(crate) const PIVOT: &str = "WCS origin from the rotary pivot";
/// The check box that states the figure (or clears it).
pub(crate) const STATE_PIVOT: &str = "This setup states its WCS origin from the rotary pivot";
/// The not-stated state.
pub(crate) const NOT_STATED: &str = "WCS origin from the rotary pivot: not stated";
/// Why the not-stated state matters, where the post refuses it.
pub(crate) const NEEDED: &str =
    "The post refuses this setup's rotary program until it is stated ([0, 0, 0] when the WCS origin is on the pivot).";
/// Where the swing checks do not judge the machine's rotary.
pub(crate) const NOT_NEEDED: &str = "The swing checks do not judge this machine's rotary, so the post does not ask for it.";
/// The zero figure, said in words.
pub(crate) const ON_PIVOT: &str = "X 0, Y 0, Z 0: the WCS origin sits on the pivot.";
/// The hover help of the caption, the check box and the fields.
pub(crate) const HELP: &str = "The WCS origin less a point on the rotary's line (for two rotaries that turn the work, \
     the point where their lines meet), in mm along the document axes (shown in the document unit). \
     [0, 0, 0] when the origin sits on the pivot. The index swing and standing checks measure the \
     sweep of the work from this point.";
/// The page with no setup to state it on.
pub(crate) const NO_SETUP: &str = "Add a setup to state its WCS origin from the rotary pivot.";

/// The accessible name of one field.
pub(crate) fn field_name(axis: &str) -> String {
    format!("WCS from pivot {axis}")
}

/// The rows, for setup `ctx` (`None` - the implicit context) on machine `m`.
pub(super) fn rows(ui: &mut Ui, state: &mut State, ctx: Option<&str>, m: &Machine) {
    let needed = swing_pivot::needed(m);
    ui.label(RichText::new(PIVOT).strong()).on_hover_text(HELP);
    let Some(name) = ctx else {
        ui.label(RichText::new(NO_SETUP).weak());
        if needed {
            ui.label(RichText::new(NEEDED).weak());
        }
        return;
    };
    let stated = swing_pivot::stated(&state.world, ctx);
    let refusal = Id::unique(("setup_wcs_from_pivot_refusal", name));
    let send = |state: &mut State, value| {
        state.pending.push_back(CommandKind::SetupWcsFromPivot { setup: name.to_owned(), value });
    };
    let mut on = stated.is_some();
    if ui.checkbox(&mut on, STATE_PIVOT).on_hover_text(HELP).changed() {
        ui.data_mut(|d| d.remove::<String>(refusal));
        send(state, on.then_some([0.0; 3]));
    }
    let Some(v) = stated else {
        ui.data_mut(|d| d.remove::<String>(refusal));
        if needed {
            ui.colored_label(ui.visuals().error_fg_color, NOT_STATED);
            ui.label(RichText::new(NEEDED).weak());
        } else {
            ui.label(RichText::new(NOT_STATED).weak());
            ui.label(RichText::new(NOT_NEEDED).weak());
        }
        return;
    };
    if let Some(next) = xyz_rows(ui, state.units(), v) {
        match swing_pivot::invalid(Some(next)) {
            Some(why) => {
                ui.data_mut(|d| d.insert_temp(refusal, format!("Refused: {why}. The stated figure is kept.")));
            }
            None => {
                ui.data_mut(|d| d.remove::<String>(refusal));
                send(state, Some(next));
            }
        }
    }
    if let Some(why) = ui.data(|d| d.get_temp::<String>(refusal)) {
        ui.colored_label(ui.visuals().error_fg_color, why);
    }
    if v == [0.0; 3] {
        ui.label(RichText::new(ON_PIVOT).weak());
    }
}

/// Three length fields for `value` (mm), one row for each axis so that
/// they fit a narrow pane; the edited triple when one is committed. The
/// seam's commit policy (#5038): typed text waits for Enter, Tab or focus
/// loss, focus without typing writes nothing, and text that is no finite
/// number is refused by the field with its own line.
fn xyz_rows(ui: &mut Ui, u: Unit, value: [f64; 3]) -> Option<[f64; 3]> {
    let mut out = None;
    for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
        ui.horizontal(|ui| {
            let mut d = units::to_display(value[i], u);
            let speed = if u == Unit::Millimeters { 0.1 } else { 0.1 / 25.4 };
            let label = ui.label(field_name(axis));
            let suffix = format!(" {}", u.suffix());
            let field = Field { suffix: &suffix, ..Field::new(speed) };
            let resp = add(ui, &mut d, UNBOUNDED, field).labelled_by(label.id).on_hover_text(HELP);
            if resp.changed() {
                let mm = units::from_display(d, u);
                if (mm - value[i]).abs() > 1e-9 {
                    let mut next = value;
                    next[i] = mm;
                    out = Some(next);
                }
            }
        });
    }
    out
}
