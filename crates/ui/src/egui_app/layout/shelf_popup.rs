//! Popup lifetime for the Browser and form choices, over egui's combo menus.
//! Provenance: CamCraft document and window state over egui's public popup API.

use egui::{Context, Id, LayerId, Popup, Response};

use crate::state::State;

const POPUP: &str = "camcraft-shelf-popup";
const SUBJECT: &str = "camcraft-shelf-popup-subject";

#[derive(Clone, Copy, PartialEq)]
struct Subject {
    document: u64,
    windows: [bool; 17],
    modal: Option<LayerId>,
}

pub(crate) fn sync(ctx: &Context, state: &State) {
    let subject = Subject {
        document: state.doc_version,
        windows: [
            state.post_dialog.is_some(),
            state.tool_library.is_some(),
            state.tool_shape_editor.is_some(),
            state.settings.open,
            state.post_window.is_some(),
            state.machines_pane.window.is_some(),
            state.machine_editor.is_some(),
            state.post_view.is_some(),
            state.post_refusal.is_some(),
            state.import_failure.is_some(),
            state.unsaved_prompt.is_some(),
            state.step_units_ask.is_some(),
            state.dxf_units_prompt.is_some(),
            state.mode_prompt.is_some(),
            state.report_open,
            state.tips_open,
            state.panel_setups_open,
        ],
        modal: ctx.memory(|m| m.top_modal_layer()),
    };
    let key = Id::unique(SUBJECT);
    let previous = ctx.data(|d| d.get_temp::<Subject>(key));
    if previous != Some(subject) {
        dismiss(ctx);
        ctx.data_mut(|d| d.insert_temp(key, subject));
    }
}

pub(super) fn watch(response: &Response) {
    let popup = response.id.with("popup");
    if Popup::is_id_open(&response.ctx, popup) {
        response.ctx.data_mut(|d| d.insert_temp(Id::unique(POPUP), popup));
    }
}

pub(crate) fn dismiss(ctx: &Context) {
    if let Some(popup) = ctx.data_mut(|d| d.remove_temp::<Id>(Id::unique(POPUP))) {
        Popup::close_id(ctx, popup);
    }
}
