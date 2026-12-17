//! #7091: the model's through bores, recognised on the verdict's own
//! facets, for the program verdict's chord-band credit
//! (`credit_through_bores`), and the line that names what it left
//! unjudged. Provenance: the hole recogniser's circle fit to the wall's
//! vertices (`drilling::analyze`); no vendor material.

use super::carry_credits::{CreditScope, Mapping, classify};
use super::{Deviation, Dexel, Planned, StockError, credit_through_bores};
use crate::geometry::{Point3, Triangle};
use crate::operation::tool_law::DRILL_GEOMETRY_SLACK as SLACK;
use camcraft_sim::stock_sim::ThroughBore;
use flecs_ecs::prelude::World;

#[path = "stock_sim_bore_axes.rs"]
mod axes;

pub(super) type Credits = Vec<(ThroughBore, usize)>;

/// The vertical through holes of `facets` (already in the verdict's
/// frame), as bores the credit can check against the same facets.
fn through_bores(facets: &[Triangle]) -> Vec<ThroughBore> {
    let (holes, _, _) = crate::drilling::analyze(facets);
    holes
        .into_iter()
        .filter(|h| h.through)
        .map(|h| ThroughBore { x: h.xy.x, y: h.xy.y, r: h.radius, z_lo: h.floor_z, z_hi: h.entry_z })
        .collect()
}

pub(super) fn credit_face(
    scope: &CreditScope<'_>,
    underside: bool,
    dev: &mut Deviation,
    dex: &Dexel,
    facets: &[Triangle],
    unmirrored: &[Triangle],
    credited: &mut Credits,
) {
    if dev.gouge_cells == 0 {
        return;
    }
    let ops: Vec<_> = scope.ops.iter().filter_map(|op| {
        let map = classify(scope.world, op.setup.as_deref(), scope.spanned, scope.frame, underside)?;
        Some((op, map))
    }).collect();
    if !ops.iter().any(|(op, _)| op.bore_drill_radius.is_some()) {
        return;
    }
    let tol = dev.tol;
    let bores = through_bores(facets);
    let drill_axes = axes::for_bores(scope.world, scope.frame.as_deref(), unmirrored, &bores, underside);
    credited.extend(credit_through_bores(dev, dex, facets, &bores, |bore, k, part_z| {
        let Some(drill_axis) = drill_axes[bore].as_ref() else {
            return false;
        };
        let c = dex.center(k % dex.nx, k / dex.nx);
        drilled_column(&ops, drill_axis, Point3::new(c.x, c.y, part_z), dex.top_at(k), dex.cell, tol).unwrap_or(false)
    }));
}

/// Replay the candidate column with the same cutter atoms as the walk.
/// A matching drill must explain the cut in the bore. A separate
/// cutter that would gouge this column keeps the conviction, even if the
/// drill later lowered the column further.
fn drilled_column(
    ops: &[(&Planned, Mapping)],
    bore: &ThroughBore,
    part: Point3,
    top: f64,
    pitch: f64,
    tol: f64,
) -> Result<bool, StockError> {
    let mut drilled = false;
    for &(op, map) in ops {
        let at = map.unpoint(part);
        let mut other = Dexel::block(at.x - pitch * 0.5, at.y - pitch * 0.5, at.x, at.y, at.z, pitch)?;
        if other.nx != 1 || other.ny != 1 {
            return Ok(false);
        }
        other.set(0, at.z);
        let same_size = op.bore_drill_radius.is_some_and(|r| (r - bore.r).abs() <= SLACK);
        if same_size {
            let axis = map.unpoint(Point3::new(bore.x, bore.y, bore.z_lo));
            let on_axis = |p: Point3| (p.x - axis.x).abs() <= SLACK && (p.y - axis.y).abs() <= SLACK;
            let (drill, rest): (Vec<_>, Vec<_>) = op.moves.iter().copied()
                .partition(|m| m.arc.is_none() && on_axis(m.from) && on_axis(m.to));
            let mut matching = other.clone();
            op.cut_column(&mut matching, &drill)?;
            let expected = map.unpoint(Point3::new(part.x, part.y, top));
            let depth = matching.top_at(0);
            drilled |= depth < at.z - tol && (depth - expected.z).abs() <= SLACK;
            op.cut_column(&mut other, &rest)?;
        } else {
            op.cut_column(&mut other, &op.moves)?;
        }
        if other.top_at(0) < at.z - tol {
            return Ok(false);
        }
    }
    Ok(drilled)
}

/// The not-judged line for the columns the credit cleared, one entry per
/// bore; `None` when it cleared none.
pub(super) fn credit_note(world: &World, credited: &[(ThroughBore, usize)]) -> Option<String> {
    if credited.is_empty() {
        return None;
    }
    let u = crate::units::of(world);
    let each: Vec<String> = credited
        .iter()
        .map(|(b, n)| {
            format!(
                "{n} cell(s) at the wall of the through hole Ø{} {} at ({}, {})",
                crate::units::len(2.0 * b.r, u, 2),
                u.suffix(),
                crate::units::len(b.x, u, 2),
                crate::units::len(b.y, u, 2)
            )
        })
        .collect();
    Some(format!(
        "{} not judged: the model's facets there are chords of the round wall, not the part",
        each.join(", ")
    ))
}

/// `a` and `b` as one line, either alone, or nothing.
pub(super) fn join(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(format!("{a}; {b}")),
        (a, b) => a.or(b),
    }
}
