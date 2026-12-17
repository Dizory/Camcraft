//! #6302: the Browser header keeps View, Expand all and Collapse all on one
//! row at the default pane width (the second row hid the tree's top).
//! Gate map: covers ui::egui_app::browser_pane.
//! Provenance: our own test over our own UI; no HSMWorks material.

use super::*;
use egui::accesskit::Role;

#[test]
fn view_expand_all_and_collapse_all_share_one_row_at_the_default_width() {
    for size in [Vec2::new(1280.0, 720.0), Vec2::new(1366.0, 768.0)] {
        let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(4);
        let view = h.get_by(|n| n.role() == Role::ComboBox && n.label().is_some_and(|l| l.contains("View"))).rect();
        let expand = h.get_by_role_and_label(Role::Button, "Expand all").rect();
        let collapse = h.get_by_role_and_label(Role::Button, "Collapse all").rect();
        assert!((view.top() - expand.top()).abs() < 3.0, "View and Expand all on one row: {view:?} {expand:?}");
        assert!((collapse.top() - expand.top()).abs() < 1.0, "Collapse all on the same row: {collapse:?} {expand:?}");
        assert!(view.right() <= expand.left() && expand.right() <= collapse.left(), "in order, no overlap");
    }
}
