//! The exact ride (#6594 S3a part 2): the one verify rule that holds a 2D
//! Chamfer or a Trace on a reduced-fidelity model to the true edge, so that
//! the program gate may take it. No law could before: the ride was the
//! mesh's own edge, off the true one by the mesh's chord error.
//!
//! The rule reads the moves that the post will write, not how they were made.
//! It is asked live at the gate and nothing of its answer is stored. Every
//! feed must be one of two things: a plunge or lift straight down or up over
//! the edge, or a level move in plan view, and then EVERY point of it must
//! stand on the exact edge (`level_edge::prove`). No lead, link or ramp is
//! excused: a feed away from the edge refuses the operation. Rapids are not
//! judged here; the rapid laws judge them as on any model.
//!
//! The budget is [`BUDGET_MM`] for everything together at each edge: the gap
//! that the import measured between the edge and its faces, the edge's own
//! level error, the rounding of the posted numbers, and the ride's error.
//! An edge that uses the budget up carries no ride. Whatever the rule does
//! not know how to judge keeps today's refusal.
//! Provenance: our own design (#6594). No HSMWorks material consulted.

use camcraft_geometry::level_edge::{prove, Allowed, Piece};
use flecs_ecs::prelude::World;
use serde_json::Value;

use super::{status_of, OpParams, OpStatus, SrcRef};
use crate::cl::{ArcPlane, MoveKind, Toolpath};
use crate::model;
use crate::schema::Operation;
use crate::units::Unit;

/// The whole budget of a ride against the true edge, mm (owner decision O4):
/// the gouge tolerance, never more.
const BUDGET_MM: f64 = super::material::GOUGE_TOL;
/// The most edge tests for one operation: past it nothing is proved.
const WORK_MAX: usize = 4_000_000;
/// Two numbers of one level, mm: above the lattice of the moves (1e-6).
const SAME_MM: f64 = 2e-6;

/// What a proved operation rides.
#[derive(Debug, Clone, PartialEq)]
pub struct Ridden {
    /// The models whose edges it rides.
    pub models: Vec<String>,
    pub edges: usize,
    /// The largest distance to the true edge, every share of the budget
    /// counted, mm. Never over [`BUDGET_MM`].
    pub within_mm: f64,
}

/// Whether a program may carry `op` although its kind has no law that reads
/// a coarse model.
#[must_use]
pub fn holds(world: &World, name: &str, op: &Operation) -> bool {
    judge(world, name, op).is_ok()
}

/// The proof of `op` (the live operation `name`), or the first reason why the
/// refusal stays.
pub fn judge(world: &World, name: &str, op: &Operation) -> Result<Ridden, &'static str> {
    let SrcRef::Selection(items) = &op.src else { return Err("only picked edge chains are judged") };
    if !super::exact_loop::kind_can(&op.params) {
        return Err("only a 2D Chamfer from its tip and a plain Trace are judged");
    }
    if super::exact_loop::tables(world, items, &op.params).is_none() {
        return Err("a pick is no edge chain of a model whose STEP file was read in this session");
    }
    if op.area != super::AreaControls::default() {
        return Err("the area controls move the loop off its edge");
    }
    let setup = op.setup.as_deref();
    frame_problem(world, setup)?;
    if crate::setup_post_options::of(world, setup).smoothing {
        return Err("smoothing lets the control leave the ride");
    }
    if crate::pattern_folder::folders(world).iter().any(|(_, d)| d.members.iter().any(|m| m == name)) {
        return Err("a pattern folder moves the ride");
    }
    let entity = model::find_by_name(world, name).ok_or("the operation is gone")?;
    if model::operation_of(world, &entity).as_ref() != Some(op) {
        return Err("the operation is not the one that was generated");
    }
    if status_of(world, &entity) != OpStatus::Ok {
        return Err("the toolpath is not up to date");
    }
    let chains = super::exact_loop::chains(world, setup, items, &op.params)?;
    let heights = super::resolve_params(world, setup, Some(&op.src), &op.params).map_err(|_| "the heights do not resolve")?;
    let top = heights.top.filter(|z| z.is_finite()).ok_or("the operation has no top height")?;
    // A cone rides with its tip below the edge by the depth of the face.
    let drop = match &op.params {
        OpParams::Chamfer2D { width, angle_deg, .. } => Some(width * angle_deg.to_radians().tan()),
        _ => None,
    };
    let step = match crate::units::of(world) {
        Unit::Millimeters => 0.000_5,
        Unit::Inches => 0.000_05 * 25.4,
    };
    let edges: Vec<camcraft_geometry::level_edge::LevelEdge> = chains.edges().copied().collect();
    let toolpath = model::toolpath_of(world, &entity).ok_or("there is no toolpath")?;
    let left = ride(&toolpath.path, &edges, top, drop, step)?;
    let mut models: Vec<String> = items.iter().map(|g| g.entity.clone()).collect();
    models.sort();
    models.dedup();
    Ok(Ridden { models, edges: edges.len(), within_mm: (BUDGET_MM - left).max(0.0) })
}

/// The frames that the rule can follow: the first setup, upright and square,
/// on a mill. A later setup stands on a part that was turned over or clamped
/// again, and a turned work offset posts other numbers than the moves hold.
fn frame_problem(world: &World, setup: Option<&str>) -> Result<(), &'static str> {
    if crate::setup::effective(world, setup) != crate::setup::first(world) {
        return Err("only the first setup is judged");
    }
    if crate::part_in_spindle::of(world, setup).is_some() {
        return Err("the part stands in a spindle");
    }
    let turned = crate::posting::wcs_yaw(world, setup).is_some_and(|y| y != 0.0)
        || crate::setup_wcs_flip::of_setup(world, setup) != [false; 3]
        || crate::setup_wcs_tilt::setup_problem(world, setup).is_some();
    if turned { Err("the work offset is turned, flipped or tilted") } else { Ok(()) }
}

/// Every feed of `path` on `edges`, and the least budget that is left, mm.
/// `top` is the height the operation starts from, `drop` the depth of a
/// cone's tip below it (`None`: a Trace, at any level), `step` half the last
/// digit that the post writes.
pub(super) fn ride(path: &Toolpath, edges: &[camcraft_geometry::level_edge::LevelEdge], top: f64, drop: Option<f64>, step: f64) -> Result<f64, &'static str> {
    let records = path.cycles.is_empty() && path.comps.is_empty() && path.threads.is_empty() && path.probes.is_empty() && path.plasma.is_none();
    if !records || path.skipped > 0 {
        return Err("the toolpath carries more than its moves, or is incomplete");
    }
    // A straight word is off by half a digit in X, Y and Z. An arc word adds
    // the centre (from a rounded start) and the radius it gives.
    let allowed = |round: f64| -> Vec<Allowed> {
        edges.iter().map(|e| Allowed { edge: *e, mm: BUDGET_MM - e.gap - e.off_level - (e.z - top).abs() - round }).collect()
    };
    let (straight, round) = (allowed(3.0 * step), allowed(6.0 * step));
    if straight.iter().any(|a| a.mm <= 0.0) {
        return Err("the measured gap of an edge uses the budget up");
    }
    let mut work = WORK_MAX;
    let mut left = f64::INFINITY;
    let mut rode = false;
    for m in &path.moves {
        let ends = [m.from, m.to];
        if !ends.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
            return Err("a move is not finite");
        }
        if m.axis.is_some() || m.rotary.is_some() {
            return Err("a move tilts the tool or turns the part");
        }
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let (a, b) = ([m.from.x, m.from.y], [m.to.x, m.to.y]);
        let level = (m.from.z - m.to.z).abs() <= SAME_MM;
        let (piece, on) = match m.arc {
            Some(arc) => {
                if arc.plane != ArcPlane::Xy || !level {
                    return Err("an arc is not level");
                }
                (Piece::arc(a, b, [arc.center.x, arc.center.y], arc.ccw).ok_or("an arc has no turn")?, &round)
            }
            None => (Piece::Line { a, b }, &straight),
        };
        let vertical = m.arc.is_none() && a == b;
        if !vertical {
            if !level {
                return Err("a feed moves sideways and down at once");
            }
            let z = (m.from.z + m.to.z) * 0.5;
            let ok = drop.map_or(z <= top + SAME_MM, |d| (z + d - top).abs() <= SAME_MM);
            if !ok {
                return Err("a ride is not at its height");
            }
            rode = true;
        }
        left = left.min(prove(&piece, on, &mut work).ok_or("a feed is not proved on the exact edge")?);
    }
    if rode && left.is_finite() { Ok(left) } else { Err("the toolpath rides no edge") }
}

/// The operations of the program that only [`judge`] lets through, each with
/// its proof.
fn in_program(world: &World) -> Vec<(String, Ridden)> {
    let Ok(ops) = crate::posting::program_ops(world) else { return Vec::new() };
    ops.into_iter()
        .filter_map(|(name, e)| {
            let op = model::operation_of(world, &e)?;
            let proof = judge(world, &name, &op).ok()?;
            Some((name, proof))
        })
        .collect()
}

/// The options that a program posts with, or the refusal of a script whose
/// output the rule does not know. It counts the rounding of a shipped post
/// that writes an arc by its centre; a script of the user's own, an arc by
/// its radius and an arc cut in chords are none of these.
pub(crate) fn posted(world: &World, cps: &str, options: Value) -> Result<Value, String> {
    let on = |key: &str| options.get(key).is_some_and(|v| v != &Value::Bool(false));
    let why = if crate::posting::shipped_post(cps).is_none() {
        "a post script of your own"
    } else if cps.contains("linearizeArcs") {
        "a post that cuts arcs in chords"
    } else if on("useRadiusArcs") {
        "the post option 'Use radius (R) arcs'"
    } else if on("smoothing") {
        "the smoothing option"
    } else {
        return Ok(options);
    };
    match in_program(world).first() {
        None => Ok(options),
        Some((name, _)) => Err(format!(
            "{name}: this operation rides exact edges of a model imported at reduced fidelity, and {why} writes it in a way that is not checked; use a shipped post without that option, or import the model again with a tighter tolerance"
        )),
    }
}

/// One header line for each operation that the exact ride lets through.
pub(crate) fn program_notes(world: &World) -> Vec<String> {
    in_program(world)
        .into_iter()
        .map(|(name, p)| {
            let (edges, s) = (p.edges, if p.edges == 1 { "" } else { "s" });
            format!("Exact edges: {name} rides {edges} edge{s} of model {} within {}", p.models.join(", "), crate::fidelity_note::len_bound(world, p.within_mm))
        })
        .collect()
}

#[cfg(test)]
#[path = "exact_ride_tests.rs"]
mod tests;
