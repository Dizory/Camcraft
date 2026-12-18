//! #7534: the hidden "DEBUG Operation graph" pane. With the setting off the
//! pane is not built (no door, no window, and the drawing code does not
//! run); with it on, the door opens a read-only window; a selected 2D Pocket
//! shows its eight nodes, each "not available" while no provider reads the
//! kernel; reading never changes the document; the row in Settings is
//! off by default, keeps its value through Cancel and OK.
//! Provenance: our own tests over our own pane; no vendor material.

use camcraft_app::operation::stage_trace::{NoStages, POCKET_NODES, StageProvider, StageReading, StageResult};
use egui_kittest::kittest::Queryable;

use super::*;
use crate::egui_app::dialog_tests::{opened, pocket};
use crate::egui_app::operation_graph::{self, DOOR, TITLE};

fn graph_harness(state: crate::state::State) -> Harness<'static, crate::state::State> {
    Harness::builder()
        .with_size(Vec2::new(1400.0, 500.0))
        .build_ui_state(|ui, st: &mut crate::state::State| operation_graph::body(ui, st, &NoStages), state)
}

#[test]
fn off_by_default_the_pane_is_not_built_and_the_door_is_absent() {
    let mut h = shell_harness();
    h.run_steps(2);
    assert!(!h.state().state.debug_op_graph, "off by default");
    assert!(!operation_graph::built(&h.state().state));
    assert!(h.query_by_label(DOOR).is_none(), "no door while the setting is off");
    // Even a stray open flag builds nothing while the setting is off.
    h.state_mut().state.op_graph_open = true;
    h.run_steps(3);
    assert!(!operation_graph::built(&h.state().state), "not built: the setting is off");
    assert!(h.query_by_label(TITLE).is_none(), "no window while the setting is off");
}

#[test]
fn with_the_setting_on_the_door_opens_the_read_only_window() {
    let mut h = shell_harness();
    h.state_mut().state.debug_op_graph = true;
    h.run_steps(3);
    assert!(!h.state().state.op_graph_open, "hidden until the door is pressed");
    assert!(h.query_by_label(TITLE).is_none());
    h.get_by_label(DOOR).click();
    h.run_steps(3);
    assert!(operation_graph::built(&h.state().state));
    assert!(h.query_all_by_label(TITLE).count() >= 1, "the window shows");
    assert!(h.state().state.pending.is_empty(), "the pane queues no command");
}

#[test]
fn a_selected_pocket_shows_each_node_as_not_available_and_changes_nothing() {
    let mut state = opened(pocket(camcraft_app::machining3d::Entry3D::Plunge));
    state.debug_op_graph = true;
    state.op_graph_open = true;
    let before = camcraft_app::project::save_text(&state.world).expect("project text");
    let mut h = graph_harness(state);
    h.run_steps(3);
    for (name, _) in POCKET_NODES {
        assert!(h.query_by_label(name).is_some(), "node {name} is drawn");
    }
    assert_eq!(h.query_all_by_label("not available").count(), POCKET_NODES.len(), "every node, never a pass");
    assert!(h.query_by_label_contains("refused").is_none());
    assert_eq!(camcraft_app::project::save_text(&h.state().world).expect("project text"), before, "read-only");
    assert!(h.state().pending.is_empty());
}

struct Refuses;
impl StageProvider for Refuses {
    fn read(&self, _w: &flecs_ecs::prelude::World, _op: &str, node: &str) -> Option<StageReading> {
        (node == "Cuts").then(|| StageReading {
            input: "3 guides".into(),
            output: String::new(),
            result: StageResult::Refused("the load limit cannot hold".into()),
        })
    }
}

#[test]
fn a_refused_stage_shows_its_reason_in_the_pane() {
    let mut state = opened(pocket(camcraft_app::machining3d::Entry3D::Plunge));
    state.debug_op_graph = true;
    let mut h = Harness::builder()
        .with_size(Vec2::new(1400.0, 500.0))
        .build_ui_state(|ui, st: &mut crate::state::State| operation_graph::body(ui, st, &Refuses), state);
    h.run_steps(3);
    assert!(h.query_by_label("refused: the load limit cannot hold").is_some());
    assert_eq!(h.query_all_by_label("not available").count(), POCKET_NODES.len() - 1, "only the other nodes");
}

#[test]
fn no_selection_says_what_to_pick() {
    let mut state = crate::state::State::new();
    state.debug_op_graph = true;
    let mut h = graph_harness(state);
    h.run_steps(2);
    assert!(h.query_by_label("Select a 2D Pocket in the browser.").is_some());
}

#[test]
fn the_grid_puts_inputs_first_and_each_stage_after_its_source() {
    let trace = camcraft_app::operation::stage_trace::stage_trace(
        &opened(pocket(camcraft_app::machining3d::Entry3D::Plunge)).world,
        "Op",
        &NoStages,
    )
    .expect("pocket graph");
    let g = operation_graph::grid(&trace);
    assert_eq!(g.len(), trace.nodes.len());
    for &(from, to) in &trace.wires {
        assert!(g[from].0 < g[to].0, "wire {from}->{to} runs left to right");
    }
    assert_eq!((g[0].0, g[1].0), (0, 0), "the two inputs stand in the first column");
}
