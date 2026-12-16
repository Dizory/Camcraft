//! #5962 / #5546: the "New blank" next-step button on every kit built-in
//! theme. The button takes the kit's primary look, so its ink and fill come
//! from the kit palette, not from CamCraft's own on-accent pair.
//! Two kit themes read under 4.5:1 today (a kit finding, reported on the PR;
//! no local colour is added). The test pins that set: a new low theme, or a
//! kit fix, turns it red so that the list is updated on purpose.
//! Gate map: pins the label contrast of the next-step button per kit theme.
//! Provenance: our own test, specced from the kit's public theme list.

use super::machines_edit::new_blank_paint;
use super::machines_pane::{harness_with_user_dir, open_machines};
use super::*;
use crate::egui_app::theme_files;

#[test]
fn the_new_blank_label_reads_at_the_body_tier_on_every_kit_theme() {
    theme_files::install();
    let mut h = harness_with_user_dir(None);
    h.run();
    open_machines(&mut h);
    let mut low = Vec::new();
    for k in theme_files::kit_themes() {
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(k.id.clone()));
        h.state_mut().state.machines_pane.kind_filter = Some(0);
        h.run_steps(4);
        let (ink, fill) = new_blank_paint(&h);
        let r = crate::egui_app::contrast::ratio(ink, fill);
        eprintln!("kit theme {}: New blank {r:.2}:1", k.id);
        if r < crate::egui_app::contrast::BODY {
            low.push(k.id.clone());
        }
    }
    assert!(!theme_files::kit_themes().is_empty(), "the kit themes are installed");
    assert_eq!(low, ["solarized-light", "solarized-dark"], "kit themes under the body tier (kit findings, no local colour)");
}
