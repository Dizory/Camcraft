//! #7091: the model's through bores, recognised on the verdict's own
//! facets, for the program verdict's true-circle credit
//! (`credit_through_bores`). Provenance: the hole recogniser's circle fit
//! to the wall's vertices (`drilling::analyze`); no vendor material.

use crate::geometry::Triangle;
use camcraft_sim::stock_sim::ThroughBore;

/// The vertical through holes of `facets` (already in the verdict's
/// frame), as bores the credit can check against the same facets.
pub(super) fn through_bores(facets: &[Triangle]) -> Vec<ThroughBore> {
    let (holes, _, _) = crate::drilling::analyze(facets);
    holes
        .into_iter()
        .filter(|h| h.through)
        .map(|h| ThroughBore { x: h.xy.x, y: h.xy.y, r: h.radius, z_lo: h.floor_z, z_hi: h.entry_z })
        .collect()
}
