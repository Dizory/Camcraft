//! The first setup steps of a new document (#7017): ONE list that the
//! Browser footer and the Properties pane both draw, so the two guides
//! cannot differ. Each step names the control that does it.
//! Provenance: our own UI design (revD mockups, #5498); no HSMWorks material.

use std::sync::LazyLock;

use egui::Ui;

use camcraft_app::setup;

use super::browser_tree::Leaf;
use super::layout::{note, small_button};
use crate::state::{SetupPage, State};

/// One first step: what to set and where the control is.
pub(crate) struct Step {
    pub name: &'static str,
    pub control: &'static str,
}

/// The steps, in the order to do them. The ribbon has no Machine button:
/// the Machine row of the Browser is its control.
pub(crate) const STEPS: [Step; 4] = [
    Step { name: "Machine", control: "Browser, Machine row" },
    Step { name: "Stock", control: "Setup ribbon, Stock" },
    Step { name: "Origin (WCS)", control: "Setup ribbon, Origin" },
    Step { name: "Tools", control: "Setup ribbon, Tools" },
];

/// The line after the steps.
pub(crate) const THEN: &str = "Then add the operations, in program order.";

/// The heading of the guide in both panes.
pub(crate) const HEADING: &str = "Set up first";

/// The text of each step, built once.
static LINES: LazyLock<[String; 4]> = LazyLock::new(|| {
    let mut n = 0;
    STEPS.each_ref().map(|s| {
        n += 1;
        format!("{n}. {} ({})", s.name, s.control)
    })
});

/// The text of the steps, one line each.
pub(crate) fn lines() -> &'static [String; 4] {
    &LINES
}

/// Draw the guide: the heading, the steps, the closing line.
pub(crate) fn guide(ui: &mut Ui) {
    ui.strong(HEADING);
    for line in lines() {
        note(ui, line.as_str());
    }
    note(ui, THEN);
}

/// Draw the guide and the button that opens the machine choice.
pub(crate) fn guide_with_machine_door(ui: &mut Ui, state: &mut State) {
    guide(ui);
    if small_button(ui, "Choose machine").clicked() {
        let name = setup::active(&state.world).unwrap_or_default();
        super::browser_pane::click(state, Leaf::Page(name, SetupPage::Machine));
    }
}
