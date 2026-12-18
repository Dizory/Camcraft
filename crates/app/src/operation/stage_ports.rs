//! The ports of the 2D Pocket's operation graph (#7534): for each node,
//! the values that go in and come out, each as one read-only row
//! `label: value`. The label names the direction, the node at the other
//! end and the data ("In from Guides · guides"), so the graph reads as a
//! data flow. An In from "operation" is a parameter that the stage reads
//! from the operation itself; it has no wire.
//!
//! Values come, in this order, from the operation's stored parameters
//! ([`super::stage_values`]), from a [`StageReading`] for a stage output,
//! and else they read "not available" (the kernel stage outputs are owed
//! to #7536). No value is made up, and nothing here runs a stage.
//!
//! The data names follow the chain of stages in
//! `docs/design/path-kernel-k0-rev3.md` section 2.1 (guide: spiral, fronts,
//! rings or rows; order: direction, branch order, start points; load: the
//! load limit check; link: stay down or lift; entry/exit).
//! Provenance: our own design, specced from issue #7534 and the
//! maintainer's order on it; no vendor material.

use flecs_ecs::prelude::World;

use super::stage_trace::StageReading;
use super::stage_values::{boundary, height, len, num, tool, word};
use crate::schema::Operation;

/// The value of a port that no source can read yet.
pub const NOT_AVAILABLE: &str = "not available";

/// The peer of a port that the stage reads from the operation's own
/// parameters (no wire).
pub const OPERATION: &str = "operation";

/// The peer of the last stage's output: the toolpath (not a node).
pub const TOOLPATH: &str = "toolpath";

/// The direction of a port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDir {
    In,
    Out,
}

/// One row of a node: a port and its value. `peer` is the node at the
/// other end (or [`OPERATION`] / [`TOOLPATH`]); `wired` says that a wire
/// of the trace joins the two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub dir: PortDir,
    pub peer: &'static str,
    pub name: &'static str,
    pub wired: bool,
    pub value: String,
}

impl Port {
    /// "In from Guides · guides" or "Out to Order · guides".
    #[must_use]
    pub fn label(&self) -> String {
        match self.dir {
            PortDir::In => format!("In from {} · {}", self.peer, self.name),
            PortDir::Out => format!("Out to {} · {}", self.peer, self.name),
        }
    }

    /// The row a node shows: `label: value` ("-" never; an empty value
    /// reads "not available").
    #[must_use]
    pub fn line(&self) -> String {
        let v = self.value.trim();
        format!("{}: {}", self.label(), if v.is_empty() { NOT_AVAILABLE } else { v })
    }
}

fn param(name: &'static str, value: String) -> Port {
    Port { dir: PortDir::In, peer: OPERATION, name, wired: false, value }
}

fn wire_in(peer: &'static str, name: &'static str, value: String) -> Port {
    Port { dir: PortDir::In, peer, name, wired: true, value }
}

fn wire_out(peer: &'static str, name: &'static str, value: String) -> Port {
    Port { dir: PortDir::Out, peer, name, wired: peer != TOOLPATH, value }
}

/// The text of a reading, or "not available" when it is empty.
fn or_na(s: Option<&str>) -> String {
    match s.map(str::trim) {
        Some(v) if !v.is_empty() => v.to_owned(),
        _ => NOT_AVAILABLE.to_owned(),
    }
}

/// What a stage hands on: its reading's output, else "not available".
fn out_of(readings: &dyn Fn(&str) -> Option<StageReading>, stage: &str) -> String {
    or_na(readings(stage).as_ref().map(|r| r.output.as_str()))
}

/// What a stage takes from `source`: the source's output, else the
/// stage's own reading of its input, else "not available".
fn in_of(readings: &dyn Fn(&str) -> Option<StageReading>, source: &str, stage: &str) -> String {
    let up = out_of(readings, source);
    if up != NOT_AVAILABLE {
        return up;
    }
    or_na(readings(stage).as_ref().map(|r| r.input.as_str()))
}

/// The ports of the 2D Pocket node `node`, in row order (In rows first).
/// `readings` answers for a stage by its node name (`None` = no reading).
/// An operation that is no 2D Pocket, or an unknown node, has no ports.
#[must_use]
pub fn pocket_ports(world: &World, op: &Operation, node: &str, readings: &dyn Fn(&str) -> Option<StageReading>) -> Vec<Port> {
    let super::OpParams::Pocket {
        floor_stock,
        stepover,
        stock_to_leave,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        stepdown,
        feed,
        plunge_feed,
        climb,
        strategy,
        entry,
        helix_radius,
        links,
        optimal_load,
        pass_start,
        ..
    } = &op.params
    else {
        return Vec::new();
    };
    let unit = crate::units::of(world);
    let u = unit.suffix();
    let levels = format!("top {}, bottom {} {u}", height(top_z, unit), height(bottom_z, unit));
    let retract = retract_z.as_ref().map_or_else(|| "none (hops at clearance)".to_owned(), |h| format!("{} {u}", height(h, unit)));
    let planes = format!("clearance {} {u}, retract {retract}", height(clearance_z, unit));
    match node {
        "Boundaries" => vec![
            wire_out("Guides", "boundary", boundary(&op.src)),
            // The loops (count, closed, length) are the region stage's
            // output: owed to #7536, never guessed here.
            wire_out("Guides", "loops", NOT_AVAILABLE.to_owned()),
        ],
        "Heights" => vec![wire_out("Cuts", "levels", levels), wire_out("Entry and exit", "planes", planes)],
        "Guides" => vec![
            wire_in("Boundaries", "boundary", boundary(&op.src)),
            wire_in("Boundaries", "loops", NOT_AVAILABLE.to_owned()),
            param("tool", tool(world, op, unit)),
            param("strategy", word(strategy)),
            param("stepover", format!("{} {u}", len(*stepover, unit))),
            param("stock to leave", format!("wall {}, floor {} {u}", len(*stock_to_leave, unit), len(*floor_stock, unit))),
            param("pass start", word(pass_start)),
            wire_out("Order", "guides", out_of(readings, "Guides")),
        ],
        "Order" => vec![
            wire_in("Guides", "guides", in_of(readings, "Guides", "Order")),
            param("direction", if *climb { "climb" } else { "conventional" }.to_owned()),
            wire_out("Load control", "ordered guides", out_of(readings, "Order")),
        ],
        "Load control" => vec![
            wire_in("Order", "ordered guides", in_of(readings, "Order", "Load control")),
            param("load limit", format!("ae/D {} (strategy {})", num(*optimal_load), word(strategy))),
            param("tool", tool(world, op, unit)),
            wire_out("Cuts", "checked passes", out_of(readings, "Load control")),
        ],
        "Cuts" => vec![
            wire_in("Load control", "checked passes", in_of(readings, "Load control", "Cuts")),
            wire_in("Heights", "levels", levels),
            param("stepdown", format!("{} {u}", len(*stepdown, unit))),
            param("feed", format!("cut {}, plunge {} {}", len(*feed, unit), len(*plunge_feed, unit), unit.feed_suffix())),
            wire_out("Links", "cuts", out_of(readings, "Cuts")),
        ],
        "Links" => vec![
            wire_in("Cuts", "cuts", in_of(readings, "Cuts", "Links")),
            param(
                "links",
                format!("level {}, pass {}, max stay-down {} {u}", word(&links.level), word(&links.pass), len(links.max_stay_down, unit)),
            ),
            wire_out("Entry and exit", "linked passes", out_of(readings, "Links")),
        ],
        "Entry and exit" => vec![
            wire_in("Links", "linked passes", in_of(readings, "Links", "Entry and exit")),
            wire_in("Heights", "planes", planes),
            param("entry", format!("{}, helix radius {} {u}", word(entry), len(*helix_radius, unit))),
            param(
                "leads",
                {
                    let a = &links.approach;
                    let r = if a.arc_radius == 0.0 { "auto (tool diameter)".to_owned() } else { format!("{} {u}", len(a.arc_radius, unit)) };
                    let sweep = if a.arc_sweep == 0.0 { "auto".to_owned() } else { format!("{} deg", num(a.arc_sweep)) };
                    format!("arc radius {r}, sweep {sweep}")
                },
            ),
            wire_out(TOOLPATH, "toolpath", out_of(readings, "Entry and exit")),
        ],
        _ => Vec::new(),
    }
}
