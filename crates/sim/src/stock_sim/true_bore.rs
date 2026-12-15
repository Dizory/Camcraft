//! A recognised through bore is air on its true circle (#7091): the
//! program verdict's credit for the columns a model's mesh fills only
//! because its facets are chords of a round hole wall.
//!
//! Provenance: elementary geometry - a facet of a curved wall is a chord
//! of the true surface and its vertices lie on that surface, so the mesh
//! of a round hole stands inside the true hole by the chord's sagitta.
//! The verdict is this codebase's own column deviation (`deviate`).
//! Nothing from vendor binaries or output.
//!
//! The law: a column whose centre is strictly inside the true circle of a
//! through bore has no part in it - not on top and not below - so a
//! gouge charged there by the mesh's chord is no gouge; the column is
//! unjudged (NaN), as a column of air is. The true circle is the circle
//! through the wall's own vertices, made smaller by the worst distance of
//! any wall vertex from it, so a wall that is not a true circle credits
//! less, never more. Nothing else changes:
//!
//! - a column on or outside the circle keeps the mesh's verdict, so a
//!   tool wider than the hole, or off its axis, still convicts;
//! - a bore that does not run through the part credits nothing (its
//!   floor is part);
//! - a column whose part top stands above the bore's entry (a feature
//!   over the hole) keeps its verdict;
//! - a bore whose wall vertices are missing or off the circle by more
//!   than [`BORE_FIT_LIMIT`] credits nothing.

use super::deviate::Deviation;
use super::dexel::Dexel;
use super::edge_break::rescan_worst;
use super::kernel::part_surface;

use crate::geometry::Triangle;

/// How far a wall vertex may stand off the fitted circle before the bore
/// is not trusted as round at all (the hole recogniser's own fit limit).
pub const BORE_FIT_LIMIT: f64 = 0.02;

/// The band round the fitted circle in which a mesh vertex is read as a
/// vertex of the bore's wall.
const WALL_BAND: f64 = 0.05;

/// A vertical through bore of the model, in the verdict's own frame: the
/// axis at `(x, y)`, the radius fitted to its wall, and the Z span of its
/// wall (`z_lo` the part's bottom, `z_hi` its entry).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThroughBore {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub z_lo: f64,
    pub z_hi: f64,
}

impl ThroughBore {
    /// The radius the credit may trust: `r` less the worst distance of a
    /// wall vertex from the circle. `None` when no wall vertex is found or
    /// one is off the circle by more than [`BORE_FIT_LIMIT`].
    fn trusted_radius(&self, facets: &[Triangle]) -> Option<f64> {
        let sane = [self.x, self.y, self.r, self.z_lo, self.z_hi].iter().all(|v| v.is_finite())
            && self.r > WALL_BAND
            && self.z_hi > self.z_lo;
        if !sane {
            return None;
        }
        let (mut found, mut worst) = (false, 0.0_f64);
        for p in facets.iter().flat_map(|t| [t.a, t.b, t.c]) {
            if p.z < self.z_lo - WALL_BAND || p.z > self.z_hi + WALL_BAND {
                continue;
            }
            let off = ((p.x - self.x).hypot(p.y - self.y) - self.r).abs();
            if off <= WALL_BAND {
                found = true;
                worst = worst.max(off);
            }
        }
        (found && worst <= BORE_FIT_LIMIT).then_some(self.r - worst)
    }
}

/// Clear `dev`'s gouge columns that stand strictly inside the trusted
/// circle of one of `bores`; returns how many columns were cleared. `dex`
/// is the verdict's own lattice and `facets` the part it judged; a lattice
/// that does not match `dev` credits nothing.
pub fn credit_through_bores(dev: &mut Deviation, dex: &Dexel, facets: &[Triangle], bores: &[ThroughBore]) -> usize {
    if dev.gouge_cells == 0 || bores.is_empty() {
        return 0;
    }
    if dev.cells_x != dex.nx || dev.cells_y != dex.ny || dev.cell != dex.cell || dev.dev.len() != dex.nx * dex.ny {
        return 0;
    }
    let trusted: Vec<(ThroughBore, f64)> =
        bores.iter().filter_map(|b| b.trusted_radius(facets).map(|r| (*b, r))).collect();
    if trusted.is_empty() {
        return 0;
    }
    let tol = dev.tol;
    let part = part_surface(facets, dex.x0, dex.y0, dex.cell, dex.nx, dex.ny);
    let mut changed = 0usize;
    for iy in 0..dex.ny {
        for ix in 0..dex.nx {
            let k = ix + iy * dex.nx;
            let v = dev.dev[k];
            if v.is_nan() || v >= -tol {
                continue;
            }
            let c = dex.center(ix, iy);
            let p = part[k];
            let inside = trusted.iter().any(|(b, r)| {
                (c.x - b.x).hypot(c.y - b.y) < *r && p <= b.z_hi + tol
            });
            if inside {
                dev.dev[k] = f64::NAN;
                changed += 1;
            }
        }
    }
    if changed > 0 {
        recount(dev, dex);
    }
    changed
}

/// The gouge aggregates read again from the columns. A two-sided verdict
/// (`carry_verdict::merge`) counts a column once per side, so taking one
/// off per cleared column could leave a count with no column behind it;
/// every column still convicted is counted once, at its own value.
fn recount(dev: &mut Deviation, dex: &Dexel) {
    let a2 = dex.cell * dex.cell;
    let tol = dev.tol;
    let (cells, volume) = dev.dev.iter().filter(|v| **v < -tol).fold((0usize, 0.0_f64), |(n, s), v| (n + 1, s - v * a2));
    dev.gouge_cells = cells;
    dev.gouge_volume = volume.max(0.0);
    rescan_worst(dev, dex);
}

#[cfg(test)]
#[path = "true_bore_tests.rs"]
mod tests;
