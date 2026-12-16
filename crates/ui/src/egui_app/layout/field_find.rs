//! #6443: a find-a-field request. The command search names a field of the
//! open operation by its row label; the property page focuses that row's
//! control when it draws the row, without changing a value. The request is
//! one slot of egui temp data (no list, nothing that grows).
//!
//! #7202: the request stays until the field holds the focus over one whole
//! frame (a row that starts out of view scrolls in first, and egui drops a
//! focus that its widget does not keep), or until [`FRAME_LIMIT`] frames
//! have passed. Either end leaves one [`Ended`] record for the page to show.
//! Provenance: our own design over egui's temp data; no vendor material.

use egui::{Context, Id};

/// Frames a request may live before it ends unfocused: the search closes,
/// the page draws, the row scrolls in and its control takes the focus.
pub const FRAME_LIMIT: u64 = 30;

/// Frames the claimed control must keep the focus before the request ends:
/// egui keeps a focus for the frame it was given even when the widget is not
/// drawn, so the frame after that one proves it.
const HOLD_FRAMES: u64 = 2;

/// The open request: the row label, the frame it was asked in, and the
/// control that last claimed the focus for it (with that frame).
#[derive(Clone, Copy, Debug)]
struct Find {
    label: &'static str,
    frame: u64,
    claimed: Option<(Id, u64)>,
}

/// How the last request ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The row's control holds the focus.
    Focused(&'static str),
    /// No control of the row held the focus within [`FRAME_LIMIT`] frames.
    Expired(&'static str),
}

fn key() -> Id {
    Id::unique("camcraft.field_find")
}

fn ended_key() -> Id {
    Id::unique("camcraft.field_find.ended")
}

/// Ask the property page to focus the row labelled `label`.
pub fn request(ctx: &Context, label: &'static str) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        d.insert_temp(key(), Find { label, frame, claimed: None });
        d.remove::<Ended>(ended_key());
    });
}

fn end(ctx: &Context, how: Ended) {
    match how {
        Ended::Focused(l) => tracing::debug!(field = l, "field search: the field has the focus"),
        Ended::Expired(l) => tracing::warn!(field = l, frames = FRAME_LIMIT, "field search: the field did not take the focus"),
    }
    ctx.data_mut(|d| {
        d.remove::<Find>(key());
        d.insert_temp(ended_key(), how);
    });
}

/// Whether the row labelled `label` must scroll into view and claim the
/// focus this frame. An open request for `label` stays until its control
/// held the focus; a request older than [`FRAME_LIMIT`] frames ends.
pub fn take(ctx: &Context, label: &str) -> bool {
    let now = ctx.cumulative_frame_nr();
    let Some(f) = ctx.data(|d| d.get_temp::<Find>(key())) else {
        return false;
    };
    if now.saturating_sub(f.frame) > FRAME_LIMIT {
        end(ctx, Ended::Expired(f.label));
        return false;
    }
    if f.label != label {
        return false;
    }
    match f.claimed {
        Some((id, at)) if ctx.memory(|m| m.has_focus(id)) => {
            if now.saturating_sub(at) >= HOLD_FRAMES {
                end(ctx, Ended::Focused(f.label));
            }
            false
        }
        _ => true,
    }
}

/// The row's control `id` asked for the focus for the open request.
pub fn claimed(ctx: &Context, id: Id) {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        if let Some(mut f) = d.get_temp::<Find>(key()) {
            f.claimed = Some((id, now));
            d.insert_temp(key(), f);
        }
    });
}

/// How the last request ended, once; `None` while one is open or after the
/// record was read.
pub fn take_ended(ctx: &Context) -> Option<Ended> {
    ctx.data_mut(|d| {
        let ended = d.get_temp::<Ended>(ended_key());
        d.remove::<Ended>(ended_key());
        ended
    })
}

/// The number of open requests (0 or 1); for the leak pin.
#[cfg(test)]
pub fn open_requests(ctx: &Context) -> usize {
    usize::from(ctx.data(|d| d.get_temp::<Find>(key())).is_some())
}

#[cfg(test)]
#[path = "field_find_tests.rs"]
mod tests;
