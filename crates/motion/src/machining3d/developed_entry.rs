//! The wrap ladder's entry read at the level's own radius (#7479 slice
//! B). The rotary wrap develops the bar onto a sheet whose `s` is arc
//! length on `rho_ref`, the stock's outer radius; a level whose ball
//! centre stands on radius `z + r` is shorter around by
//! `k = (z + r) / rho_ref`. An angle the user states is a true angle, so
//! before each level's descent its ramp and helix angles are mapped onto
//! the sheet: never steeper in the world than stated. Off the wrap, or
//! with only the plunge asked, the params pass through untouched.
//!
//! Provenance: arc length on a cylinder (s = rho theta) and the bound
//! that an ellipse's perimeter is at least pi (a + b), from elementary
//! geometry; composed on this codebase's own entry laws. No vendor
//! material.

use super::hsm::Seam;
use super::params::{Entry3D, Pocket3DParams};
use crate::cl::PathBuilder;

/// Does the op ask an entry motion other than the axial plunge - at the
/// first level or at a level change?
pub(super) fn asked(p: &Pocket3DParams) -> bool {
    p.entry != Entry3D::Plunge || p.links.transition.is_some_and(|e| e != Entry3D::Plunge)
}

/// The wrap's `k` at the level plane `z`: the true length of one
/// developed millimetre around the bar there, capped at 1 so a run along
/// the axis (never shrunk) is never read steeper either. `None` off the
/// wrap or on a degenerate sheet.
fn shrink(seam: Option<&Seam>, p: &Pocket3DParams, z: f64) -> Option<f64> {
    let rho_ref = seam?.period / std::f64::consts::TAU;
    let k = (z + 0.5 * p.tool_diameter) / rho_ref;
    (rho_ref.is_finite() && rho_ref > 0.0 && k.is_finite() && k > 0.0).then(|| k.min(1.0))
}

/// `atan(f tan a)` in degrees, for an angle in (0, 90); `a` itself, to
/// the bit, where `f` shrinks nothing.
fn scaled(a: f64, f: f64) -> f64 {
    if f >= 1.0 {
        return a;
    }
    let t = (a.to_radians().tan() * f).atan().to_degrees();
    if t.is_finite() && t > 0.0 { t } else { a }
}

/// The level's params with its entry angles read at the level's radius
/// (see the module). Pass-through unless on the wrap with an entry asked.
pub(super) fn level_params(mut p: Pocket3DParams, seam: Option<&Seam>, z: f64) -> Pocket3DParams {
    if !asked(&p) {
        return p;
    }
    let Some(k) = shrink(seam, &p, z) else { return p };
    let ap = &mut p.links.approach;
    // A Ramp with no stated angle is one chord from wherever the last
    // level ended - on a bar nearly vertical: it zig-zags at the level
    // link's ramp angle instead.
    if ap.ramp_angle <= 0.0 && p.entry == Entry3D::Ramp {
        ap.ramp_angle = p.links.ramp_angle;
    }
    if ap.ramp_angle > 0.0 {
        ap.ramp_angle = scaled(ap.ramp_angle, k);
    }
    if p.links.ramp_angle > 0.0 {
        p.links.ramp_angle = scaled(p.links.ramp_angle, k);
    }
    // A developed circle is a world ellipse with semi-axes h and h k: its
    // perimeter is at least pi h (1 + k), so this pitch is never steeper.
    if ap.helix_angle > 0.0 {
        ap.helix_angle = scaled(ap.helix_angle, 0.5 * (1.0 + k));
    }
    p
}

/// The letter a level is named by: R on the wrap (the plane is a radius),
/// Z elsewhere.
pub(super) fn letter(seam: Option<&Seam>) -> char {
    if seam.is_some() { 'R' } else { 'Z' }
}

/// Name the level on every note its descent stated since `mark`, on the
/// wrap with an entry asked; each level that falls back then says so.
pub(super) fn name_level(b: &mut PathBuilder, mark: usize, seam: Option<&Seam>, p: &Pocket3DParams, z: f64) {
    if seam.is_some() && asked(p) {
        b.tag_notes_since(mark, &format!("level R {z:.3}: "));
    }
}

#[cfg(test)]
#[path = "developed_entry_tests.rs"]
mod tests;
