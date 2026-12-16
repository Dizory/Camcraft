//! #7211: the depth that a milling pass really bites, read from the stock
//! that the operations ahead leave, so that the spindle-power estimate
//! charges the material a pass removes and not a full stepdown slot.
//! Provenance: our own derivation on the program sim's column grid
//! (`camcraft_sim::stock_sim`); the power relation stays
//! `crate::cutting`'s (public handbook relations). No vendor material.
//!
//! The law. The estimate keeps its full-width ceiling (ae = D: at one
//! depth no narrower bite takes more power), and only its depth is read:
//!
//! - the deepest column that the op's own moves lower in the grid that
//!   the operations ahead leave (`rest::prior_plan`, the grid rest
//!   machining and verify read);
//! - plus the wall skin that the grid cannot resolve: the thickest stock
//!   to leave ahead over this op's own, plus one cell, standing the op's
//!   full nominal depth, charged as its area over the tool diameter;
//! - never more than the nominal depth.
//!
//! Every read that fails - nothing cut ahead (the raw stock is the
//! prior), a grid that cannot be built, a path the column grid refuses -
//! keeps the nominal ceiling. A refusal never acquits.

use flecs_ecs::prelude::World;

use crate::cl::Move;
use crate::cutting::{engagement, feed_of, tabulated, Power};
use crate::stock_sim::{self, Dexel, SimOp};
use crate::tools::{Tool, ToolKind, WorkMaterial};
use camcraft_tools::cutting;

/// [`crate::cutting::power_of_rpm`] with the axial depth held to at most
/// `ap_cap` mm (`f64::INFINITY` = the op's own numbers). `None` = not
/// claimable (the module law of `crate::cutting`).
#[must_use]
pub fn power_capped(p: &crate::operation::OpParams, tool: &Tool, m: WorkMaterial, rpm: f64, ap_cap: f64) -> Option<Power> {
    if !tabulated(tool.kind) || tool.kind == ToolKind::Taper {
        return None;
    }
    if !(tool.diameter.is_finite() && tool.diameter > 0.0 && rpm.is_finite() && rpm > 0.0) || ap_cap.is_nan() {
        return None;
    }
    let z = tool.flutes?;
    let (ap, ae) = engagement(p, tool.diameter)?;
    let ap = ap.min(tool.flute_len).min(ap_cap);
    if !(ap.is_finite() && ap > 0.0) {
        return None;
    }
    let vf = feed_of(p)?;
    let fz = vf / (rpm * f64::from(z));
    let hm = cutting::mean_chip(fz, ae / tool.diameter)?;
    let kc = cutting::kc(m.row(), hm);
    let mrr = ae * ap * vf;
    let kw = cutting::power_kw(ae, ap, vf, kc);
    kw.is_finite().then_some(Power { kw, mrr, kc })
}

/// The axial depth that `op`'s `moves` bite in the stock that the
/// operations ahead of `name` leave, with the wall skin allowance of the
/// module law, or `None` where it cannot be read (keep the nominal).
#[must_use]
pub fn bitten_depth(world: &World, name: &str, op: &crate::schema::Operation, tool: &Tool, moves: &[Move]) -> Option<f64> {
    let (nominal, _) = engagement(&op.params, tool.diameter)?;
    if !(nominal.is_finite() && nominal > 0.0) || moves.is_empty() {
        return None;
    }
    let r = tool.diameter * 0.5;
    let plan = crate::rest::prior_plan(world, name, op.setup.as_deref(), r).ok()??;
    let before = plan.simulate().ok()?;
    let corner = stock_sim::bull_corner(tool).ok()?;
    let atom = SimOp { moves, radius: r, ball: tool.kind == ToolKind::BallNose, cone: None, corner };
    let lowered = deepest_lowering(&before, &atom)?;
    let own = crate::operation::stock_to_leave_of(&op.params);
    let own = if own.is_finite() { own.max(0.0) } else { 0.0 };
    let skin = (plan.leave() - own).max(0.0) + before.cell;
    let depth = lowered + skin * nominal / tool.diameter;
    depth.is_finite().then_some(depth.clamp(0.0, nominal))
}

/// The most that `atom` lowers any column of `before`, mm; `None` when the
/// column grid refuses the path.
fn deepest_lowering(before: &Dexel, atom: &SimOp<'_>) -> Option<f64> {
    let mut after = before.clone();
    stock_sim::simulate(&mut after, std::slice::from_ref(atom)).ok()?;
    let deepest = before
        .tops()
        .zip(after.tops())
        .map(|(b, a)| b - a)
        .filter(|d| d.is_finite())
        .fold(0.0, f64::max);
    Some(deepest)
}
