//! #5962 slice 8: the operation page keeps to the width of its pane. On
//! every operation page tab, at 1280x720 and 1366x768, each verb of the
//! action bar and each input lies inside the Properties pane: a row wider
//! than the pane must wrap or shrink, never widen the content rect (which
//! cut off "Delete operation" at the right edge and ran fields past the pane).
//! Gate map: covers ui::egui_app::op_page::actions, ui::egui_app::layout.
//! Provenance: our own layout law over the AccessKit tree.

use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

const VERBS: [&str; 6] = ["Generate", "Apply", "Clear toolpath", "Close", "Delete operation", "Export Agie inspection setup"];

fn is_input(role: Role) -> bool {
    matches!(role, Role::SpinButton | Role::TextInput | Role::MultilineTextInput | Role::ComboBox | Role::Slider)
}

fn rect_of(n: &egui_kittest::Node<'_>) -> Option<egui::Rect> {
    let b = n.accesskit_node().bounding_box()?;
    Some(egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32)))
}

/// The verbs and inputs of the Properties pane that lie past its right
/// edge (or left of its left edge), as "label: rect".
fn outside_pane(h: &Harness<'static, ShellUi>) -> (Vec<String>, usize) {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    let Some(room) = rect_of(&pane) else { return (vec!["the pane has no rect".to_owned()], 0) };
    let (mut bad, mut seen) = (Vec::new(), 0);
    for n in pane.children_recursive() {
        let node = n.accesskit_node();
        let label = node.label().unwrap_or_default();
        let verb = node.role() == Role::Button && VERBS.contains(&label.as_str());
        if !(verb || is_input(node.role())) {
            continue;
        }
        let Some(r) = rect_of(&n) else { continue };
        if r.width() <= 0.0 {
            continue;
        }
        seen += 1;
        if r.right() > room.right() + 0.5 || r.left() < room.left() - 0.5 {
            bad.push(format!("{:?} {label:?}: x {:.0}..{:.0} not inside x {:.0}..{:.0}", node.role(), r.left(), r.right(), room.left(), room.right()));
        }
    }
    (bad, seen)
}

fn harness_at(size: Vec2) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, ShellUi::seeded());
    h.run();
    h
}

fn walk(size: Vec2) {
    let mut harness = harness_at(size);
    let secs = super::super::op_tabs::SECTIONS;
    let (mut bad, mut seen, mut tabs) = (Vec::<String>::new(), 0, 0);
    for (ki, k) in camcraft_app::operation::KindInfo::ALL.iter().enumerate() {
        let cur = harness.state().state.op_ui.params.clone();
        let retyped = crate::operations::retype(&cur, ki);
        let kind = retyped.kind();
        harness.state_mut().state.op_ui.params = retyped;
        if crate::op_groups::plan_b(kind) {
            for (sec, _) in super::super::op_page::GROUPS {
                harness.state_mut().state.op_groups.set_open(kind, sec, true);
            }
            harness.run_steps(3);
            let (b, s) = outside_pane(&harness);
            (seen, tabs) = (seen + s, tabs + 1);
            bad.extend(b.into_iter().map(|b| format!("{} / groups: {b}", k.label)));
            continue;
        }
        for (si, sname) in secs.iter().enumerate() {
            if !super::super::op_tabs::has_section(kind, si) {
                continue;
            }
            harness.state_mut().state.op_tab = si;
            harness.run_steps(3);
            let (b, s) = outside_pane(&harness);
            (seen, tabs) = (seen + s, tabs + 1);
            bad.extend(b.into_iter().map(|b| format!("{} / {sname}: {b}", k.label)));
        }
    }
    assert!(tabs > 50 && seen > 500, "the walk reached only {tabs} tabs and {seen} controls");
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{} controls lie outside the pane at {size:?}:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn every_operation_page_tab_keeps_its_verbs_and_fields_in_the_pane_at_1280() {
    walk(Vec2::new(1280.0, 720.0));
}

#[test]
fn every_operation_page_tab_keeps_its_verbs_and_fields_in_the_pane_at_1366() {
    walk(Vec2::new(1366.0, 768.0));
}
