//! #7054: the post's card at the bottom centre of the view while a post is
//! checked: the kit's `progress_action` row with the stage, the time and
//! Cancel. Its meter stays empty until the check counts its stages.
//! Provenance: our own glue over the SolidCraft kit's public
//! `progress_action`; no HSMWorks material.

use egui::{Rect, Ui, pos2};
use solidcraft_ui_kit::progress_action;

use super::progress_card::{card_frame, card_width};
use crate::egui_app::issues_card::jobs::clock;
use crate::post_job::PostProgress;
use crate::state::State;

/// The card's Cancel label.
pub(crate) const CANCEL_POST: &str = "Cancel post";

/// "checking · 0:12": the stage and the time.
pub(crate) fn stage_text(p: &PostProgress) -> String {
    let stage = if p.waiting { "waiting" } else { "checking" };
    format!("{stage} \u{b7} {}", clock(p.secs))
}

/// Paint the card at the bottom centre of `free`, inside the window, and
/// return its rect.
pub(super) fn paint(ui: &mut Ui, free: Rect, state: &mut State) -> Option<Rect> {
    let p = state.post_progress()?;
    let screen = ui.ctx().content_rect();
    if !free.is_finite() || !screen.is_finite() {
        return None;
    }
    let width = card_width(free, screen);
    let frame = card_frame(ui);
    let margin = frame.total_margin().sum();
    let inner = (width - margin.x).max(0.0);
    // The row's height is known, so the card stands in its place from its
    // first frame and a quick press on Cancel does not miss it.
    let height = solidcraft_theme::Tokens::get().control_height.max(ui.spacing().interact_size.y) + margin.y;
    let left = (free.center().x - width * 0.5).clamp(screen.left(), (screen.right() - width).max(screen.left()));
    let top = (free.bottom() - height).clamp(screen.top(), (screen.bottom() - height).max(screen.top()));
    let shown = egui::Area::new(egui::Id::unique("view-post-card"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(left, top))
        .show(ui.ctx(), |ui| {
            frame.show(ui, |ui| {
                ui.set_width(inner);
                progress_action(ui, "post", &p.name, &stage_text(&p), 0.0, CANCEL_POST).clicked()
            })
            .inner
        });
    if shown.inner {
        state.cancel_post();
    }
    Some(shown.response.rect)
}
