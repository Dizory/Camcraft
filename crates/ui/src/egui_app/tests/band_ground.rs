//! #5962 slice 6: the status band's ink is measured against the colour that
//! is really behind it on the Properties card: a rendered shell, one pixel
//! beside the band, equals the kit's toolbar colour (the card's fill) in both built-in tables.
//! Gate map: covers ui::egui_app::op_page::band (the ground of its inks).
//! Provenance: our own test over our own shell; no HSMWorks material.

use super::operation_state::generate_shallow;
use super::*;

#[test]
fn the_properties_card_behind_the_band_is_the_panel_ink() {
    let _gpu = crate::headless_gpu::gpu_guard(); // #3605: the kittest renderer makes devices
    for (name, theme) in [("dark", "dark"), ("light", "light")] {
        let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::seeded());
        theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named(theme.to_owned()));
        h.run_steps(3);
        generate_shallow(&mut h);
        crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
        h.run_steps(4);
        let want = solidcraft_theme::Tokens::get().toolbar;
        let img = h.render().expect("render");
        // Left of the band, inside the card, level with the band's word row.
        let px = img.get_pixel(972, 235).0;
        let [r, g, b] = [want.r(), want.g(), want.b()];
        let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
        assert!(near(px[0], r) && near(px[1], g) && near(px[2], b), "{name}: the card pixel is {px:?}, the toolbar colour is {want:?}");
    }
}
