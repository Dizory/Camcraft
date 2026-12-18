//! The hidden "DEBUG Operation graph" pane (#7534): the selected operation
//! as a graph of its stages, read-only. A window over the dock, closed on a
//! fresh State and not built at all while the setting is off.
//!
//! The pane only reads. It draws the [`StageTrace`] that the app crate
//! builds from a [`StageProvider`]; it never runs a stage and never changes,
//! hides or reorders a result, a toolpath or a post. A node that no provider
//! read says "not available", never a pass.
//! Provenance: our own layout (layers by data flow, boxes joined by wires),
//! drawn with the plain egui painter; the node, port and one-error-per-node
//! idea is general graph-editor practice. No code copied, no vendor material.

use egui::{Align2, Context, Id, Pos2, Rect, RichText, Stroke, Ui, UiBuilder, Vec2};

use camcraft_app::operation::stage_trace::{
    NoStages, StageNode, StageProvider, StageResult, StageRole, StageTrace, stage_trace,
};

use crate::state::State;

/// The exact label of the status strip's door.
pub(crate) const DOOR: &str = "Operation graph";
/// The window title.
pub(crate) const TITLE: &str = "Operation graph (debug, read-only)";

const NODE: Vec2 = Vec2::new(176.0, 92.0);
const GAP: Vec2 = Vec2::new(44.0, 18.0);

/// Whether the pane is built this frame: the setting is on and the window
/// is open. With the setting off nothing below this runs.
pub(crate) fn built(state: &State) -> bool {
    state.debug_op_graph && state.op_graph_open
}

/// The window (called each frame from the shell). It returns at once while
/// the setting is off or the window is closed.
pub(crate) fn window(ctx: &Context, state: &mut State) {
    if !built(state) {
        return;
    }
    let _s = crate::frame_cost::span("ui/op-graph");
    let closed = super::kit_window::closable(ctx, Id::unique("operation-graph"), ("settings", TITLE), 760.0, |ui| {
        body(ui, state, &NoStages);
    });
    if closed {
        state.op_graph_open = false;
    }
}

/// The pane body for one provider (the seam a test or a later wiring uses).
pub(crate) fn body(ui: &mut Ui, state: &State, provider: &dyn StageProvider) {
    ui.label("Read-only. This pane never changes a toolpath or a post.");
    let Some(name) = state.selected_operation() else {
        ui.label("Select a 2D Pocket in the browser.");
        return;
    };
    let Some(trace) = stage_trace(&state.world, &name, provider) else {
        ui.label(format!("{name}: no stage graph for this kind of operation yet."));
        return;
    };
    ui.label(RichText::new(format!("Operation: {}", trace.operation)).strong());
    graph(ui, &trace);
}

/// The layer (column) and row of each node: a layer is one more than the
/// deepest node that wires into it. A wire that points backward is ignored,
/// so a bad trace cannot loop.
pub(crate) fn grid(trace: &StageTrace) -> Vec<(usize, usize)> {
    let n = trace.nodes.len();
    let mut layer = vec![0usize; n];
    for _ in 0..n {
        for &(from, to) in &trace.wires {
            if from < to && to < n {
                layer[to] = layer[to].max(layer[from] + 1);
            }
        }
    }
    let mut rows = vec![0usize; n.max(1)];
    layer
        .iter()
        .map(|&l| {
            let row = rows.get(l).copied().unwrap_or(0);
            if let Some(r) = rows.get_mut(l) {
                *r += 1;
            }
            (l, row)
        })
        .collect()
}

fn graph(ui: &mut Ui, trace: &StageTrace) {
    let cells = grid(trace);
    let cols = cells.iter().map(|c| c.0).max().map_or(1, |m| m + 1);
    let rows = cells.iter().map(|c| c.1).max().map_or(1, |m| m + 1);
    let size = Vec2::new(cols as f32 * (NODE.x + GAP.x), rows as f32 * (NODE.y + GAP.y));
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        let (canvas, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let rect_of = |(c, r): (usize, usize)| {
            let min = canvas.min + Vec2::new(c as f32 * (NODE.x + GAP.x), r as f32 * (NODE.y + GAP.y));
            Rect::from_min_size(min, NODE)
        };
        let wire = Stroke::new(1.5, ui.visuals().weak_text_color());
        for &(from, to) in &trace.wires {
            let (Some(a), Some(b)) = (cells.get(from), cells.get(to)) else { continue };
            let (a, b) = (rect_of(*a), rect_of(*b));
            let (p, q) = (a.right_center(), b.left_center());
            ui.painter().line_segment([p, q], wire);
            arrow_head(ui, q, wire);
        }
        for (node, cell) in trace.nodes.iter().zip(&cells) {
            node_box(ui, node, rect_of(*cell));
        }
    });
}

fn arrow_head(ui: &Ui, tip: Pos2, stroke: Stroke) {
    for dy in [-4.0, 4.0] {
        ui.painter().line_segment([tip, tip + Vec2::new(-7.0, dy)], stroke);
    }
}

fn node_box(ui: &mut Ui, node: &StageNode, rect: Rect) {
    let visuals = ui.visuals().clone();
    let (fill, edge) = match (&node.result, node.role) {
        (StageResult::Refused(_), _) => (visuals.faint_bg_color, visuals.error_fg_color),
        (_, StageRole::Input) => (visuals.extreme_bg_color, visuals.widgets.noninteractive.bg_stroke.color),
        _ => (visuals.faint_bg_color, visuals.widgets.noninteractive.bg_stroke.color),
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let tag = if node.role == StageRole::Input { "input" } else { "stage" };
    ui.painter().text(rect.right_top() + Vec2::new(-6.0, 4.0), Align2::RIGHT_TOP, tag, egui::FontId::proportional(10.0), visuals.weak_text_color());
    ui.scope_builder(UiBuilder::new().max_rect(rect.shrink(6.0)), |ui| {
        ui.label(RichText::new(node.name).strong());
        ui.add(egui::Label::new(format!("In: {}", or_dash(&node.input))).truncate());
        ui.add(egui::Label::new(format!("Out: {}", or_dash(&node.output))).truncate());
        let line = node.result.line();
        let ink = match node.result {
            StageResult::Refused(_) => visuals.error_fg_color,
            _ => super::theme::current().text_dim,
        };
        ui.add(egui::Label::new(RichText::new(line.clone()).color(ink)).truncate()).on_hover_text(line);
    });
}

fn or_dash(s: &str) -> &str {
    if s.is_empty() { "-" } else { s }
}
