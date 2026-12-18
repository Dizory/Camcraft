//! #7529: one label for each row of a group. In "Tool and cutting data"
//! the feed field and the suggestion's feed read-out were both labelled
//! "Feed", and "Spindle speed" stood beside a suggestion row called
//! "Spindle": two rows of one group carried one label, so a reader of the
//! pane, the find-a-field request (which names a row by its label) and a
//! screen reader could not tell them apart. This pins the rule on the
//! drawn page: no two rows of the group carry the same label.
//! Gate map: covers ui::egui_app::feeds_page (the suggestion read-outs).
//! Provenance: our own test; no vendor material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::contour_page::contour;
use super::*;
use crate::egui_app::op_tabs::SEC_FEEDS;
use crate::state::CommandKind;
use camcraft_app::operation::OpType;
use camcraft_app::tools::WorkMaterial;

const KIND: OpType = OpType::Contour;

/// The labels of the rows of the group "Tool and cutting data", with the
/// top of the row each one labels.
///
/// A row's label is the pane's leftmost text: it stands in the group's one
/// label column, and the row's value, read-out or result stands to its
/// right in the control column. So the leftmost column of the drawn pane is
/// the set of row labels of the open group (every other group is folded).
fn row_labels(h: &super::pane_fold::H) -> Vec<(String, f32)> {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    let rows: Vec<(String, f32, f32)> = pane
        .children_recursive()
        .filter(|n| n.accesskit_node().role() == Role::Label)
        .filter_map(|n| {
            let text = n.accesskit_node().value().map(|v| v.to_string())?;
            let r = n.rect();
            Some((text, r.left(), r.top()))
        })
        .collect();
    let left = rows.iter().map(|(_, x, _)| *x).fold(f32::INFINITY, f32::min);
    assert!(left.is_finite(), "the group draws no text at all: {:?}", rows.iter().map(|(t, ..)| t).collect::<Vec<_>>());
    rows.into_iter()
        .filter(|(_, x, _)| (*x - left).abs() < 1.0)
        .map(|(text, _, top)| (text, top))
        .collect()
}

#[test]
fn every_row_label_in_tool_and_cutting_data_is_unique() {
    let mut h = contour();
    // #7529: the suggestion rows exist only while the document states a
    // workpiece material - without one the group says why it has no
    // suggestion and draws no such row, and this test would prove nothing.
    h.state_mut().state.pending.push_back(CommandKind::SetWorkMaterial(Some(WorkMaterial::MildSteel)));
    h.run_steps(3);
    let why = camcraft_app::cutting::suggest(&h.state().state.world, "Contour1").err();
    assert!(why.is_none(), "the pin needs a live suggestion to have the rows in question: {why:?}");
    {
        let st = &mut h.state_mut().state;
        st.op_groups.show_only(KIND, SEC_FEEDS);
        st.op_tab = SEC_FEEDS;
    }
    h.run_steps(3);

    let labels = row_labels(&h);
    let drawn: Vec<&str> = labels.iter().map(|(t, _)| t.as_str()).collect();
    for wanted in ["Feed", "Spindle speed", "Suggested feed", "Suggested spindle speed"] {
        assert!(drawn.contains(&wanted), "{wanted:?} is one row of the group: {drawn:?}");
    }
    for (i, (text, top)) in labels.iter().enumerate() {
        for (other, other_top) in &labels[i + 1..] {
            assert!(
                text != other || (top - other_top).abs() < 1.0,
                "{text:?} labels two rows of \"Tool and cutting data\" (y {top:.1} and {other_top:.1}); one label for each row: {drawn:?}"
            );
        }
    }
}
