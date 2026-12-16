//! The gap that a vertical scroll area keeps on its right (#3384, #3390).
//!
//! Provenance: egui's floating scroll bar draws over the right edge of the
//! viewport, a solid one beside it (`style.spacing.scroll`); our own page
//! law, no other source.

use egui::Ui;

/// Stop the content of a vertical scroll area short of the scroll bar.
///
/// egui draws the bar over the viewport's right edge. A control flush right
/// in the content, such as a check box, then lies under the bar and the bar
/// takes the click. Call this first in the scroll area's closure. The width
/// never falls below `floor`.
pub(crate) fn keep_scroll_gutter(ui: &mut Ui, floor: f32) {
    let s = ui.spacing().scroll;
    // A solid bar (the workspace cards', UX review 4 Dec) takes its own
    // room beside the content: no gap to keep.
    if !s.floating {
        return;
    }
    let gutter = s.bar_inner_margin + s.bar_width + s.bar_outer_margin;
    ui.set_max_width((ui.available_width() - gutter).max(floor));
}

/// The height to keep under a page's scroll for the fixed band below it
/// (an action bar, a footer): the band's own height as the last frame
/// measured it (`note_band`), else `fallback`. The band then never falls
/// under the card's edge, however tall a refusal line in it is (UX review
/// 4 Dec, finding 1).
pub(crate) fn band_reserve(ui: &Ui, key: &str, fallback: f32) -> f32 {
    let id = egui::Id::unique(("scroll_band", key));
    ui.ctx().data(|d| d.get_temp::<f32>(id)).filter(|h| h.is_finite() && *h >= 0.0).unwrap_or(fallback)
}

/// Remember the band's `height` for the next frame's reserve, and ask for
/// that frame when it changed (a refusal line came or went).
pub(crate) fn note_band(ui: &Ui, key: &str, height: f32) {
    if !height.is_finite() {
        return;
    }
    let id = egui::Id::unique(("scroll_band", key));
    let before = ui.ctx().data(|d| d.get_temp::<f32>(id));
    if before.is_none_or(|b| (b - height).abs() > 0.5) {
        ui.ctx().data_mut(|d| d.insert_temp(id, height));
        ui.ctx().request_repaint();
    }
}

fn pane_right_id() -> egui::Id {
    egui::Id::unique("camcraft.pane_right")
}

/// Note the right edge of the properties pane for this frame (#5962).
pub(crate) fn note_pane_right(ctx: &egui::Context, x: f32) {
    if x.is_finite() {
        ctx.data_mut(|d| d.insert_temp(pane_right_id(), x));
    }
}

/// The room of `ui` cut at the visible properties pane, when a row
/// that is wider than the pane has widened it (egui never shrinks a ui
/// below its content, so a row draws in a child ui of this rect). A row
/// that is wider than the pane would otherwise widen the content rect of
/// its scroll area, and each later row, field and the action bar would
/// follow it past the pane. `None` when the ui keeps to the pane. The
/// room is never narrower than 120 pt.
pub(crate) fn pane_room(ui: &Ui) -> Option<egui::Rect> {
    let right = ui.ctx().data(|d| d.get_temp::<f32>(pane_right_id()))?;
    let room = ui.available_rect_before_wrap();
    let cut = right.max(room.left() + 120.0);
    (room.right() > cut + 0.5).then(|| egui::Rect::from_min_max(room.min, egui::pos2(cut, room.max.y)))
}
