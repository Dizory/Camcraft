//! Pins of the find-a-field request (#6443, #7202): it stays until the
//! claimed control kept the focus, or ends at the frame limit.
//! Provenance: our own tests over egui's temp data.

use super::*;

/// One egui pass in which `draw` runs; the texture deltas are cleared as
/// egui asks.
fn pass(ctx: &Context, mut draw: impl FnMut(&mut egui::Ui)) {
    ctx.run_ui(Default::default(), |ui| draw(ui)).textures_delta.clear();
}

/// `passes` empty frames after the request, does the row still want it?
fn wanted_after(passes: u64) -> bool {
    let ctx = Context::default();
    pass(&ctx, |_| {});
    request(&ctx, "Stepdown");
    for _ in 0..passes {
        pass(&ctx, |_| {});
    }
    take(&ctx, "Stepdown")
}

#[test]
fn an_unclaimed_request_lives_to_the_frame_limit_and_not_past_it() {
    assert!(wanted_after(1), "the next frame still wants it");
    assert!(wanted_after(FRAME_LIMIT), "at the limit it is still wanted");
    assert!(!wanted_after(FRAME_LIMIT + 1), "past the limit it ends");
}

#[test]
fn a_request_past_the_limit_ends_expired_and_leaves_no_slot() {
    let ctx = Context::default();
    request(&ctx, "Stepdown");
    for _ in 0..=FRAME_LIMIT {
        pass(&ctx, |_| {});
    }
    assert!(!take(&ctx, "Other"), "any row draw ends a stale request");
    assert_eq!(open_requests(&ctx), 0);
    assert_eq!(take_ended(&ctx), Some(Ended::Expired("Stepdown")));
    assert_eq!(take_ended(&ctx), None, "the record is read once");
}

#[test]
fn another_label_never_takes_the_request() {
    let ctx = Context::default();
    request(&ctx, "Stepdown");
    assert!(!take(&ctx, "Other"));
    assert!(take(&ctx, "Stepdown"));
    assert_eq!(open_requests(&ctx), 1, "a wanted request stays until its field holds the focus");
}

/// The row draws a focusable widget when `drawn`; it claims the focus while
/// the request wants it.
fn row(ui: &mut egui::Ui, drawn: bool) {
    let want = take(ui.ctx(), "Stepdown");
    if drawn {
        let r = ui.button("Stepdown");
        if want {
            ui.memory_mut(|m| m.request_focus(r.id));
            claimed(ui.ctx(), r.id);
        }
    } else if want {
        // A row out of reach: its control claims, but egui never sees it.
        let id = Id::unique("never drawn");
        ui.memory_mut(|m| m.request_focus(id));
        claimed(ui.ctx(), id);
    }
}

#[test]
fn a_held_focus_ends_the_request_as_focused() {
    let ctx = Context::default();
    pass(&ctx, |_| {});
    request(&ctx, "Stepdown");
    for _ in 0..4 {
        pass(&ctx, |ui| row(ui, true));
    }
    assert_eq!(open_requests(&ctx), 0, "the used request is removed");
    assert_eq!(take_ended(&ctx), Some(Ended::Focused("Stepdown")));
}

#[test]
fn a_focus_that_egui_drops_keeps_the_request_until_the_row_is_drawn() {
    let ctx = Context::default();
    pass(&ctx, |_| {});
    request(&ctx, "Stepdown");
    for _ in 0..6 {
        pass(&ctx, |ui| row(ui, false));
    }
    assert_eq!(open_requests(&ctx), 1, "a claim that egui dropped does not end the request");
    for _ in 0..4 {
        pass(&ctx, |ui| row(ui, true));
    }
    assert_eq!(take_ended(&ctx), Some(Ended::Focused("Stepdown")));
}

#[test]
fn a_focus_that_is_never_kept_ends_expired() {
    let ctx = Context::default();
    pass(&ctx, |_| {});
    request(&ctx, "Stepdown");
    for _ in 0..=FRAME_LIMIT + 1 {
        pass(&ctx, |ui| row(ui, false));
    }
    assert_eq!(open_requests(&ctx), 0);
    assert_eq!(take_ended(&ctx), Some(Ended::Expired("Stepdown")));
}
