//! Stock-solid reading for the milling hidden-rest scan (#5617).
//! Provenance: closed-solid component verification, ray-crossing parity
//! (`solid_rest`), interval union across components, and 2-D cell witness
//! clipping applied to the setup stock mesh on the hidden-rest lattice;
//! nothing from vendor binaries.
//!
//! ## The law here
//!
//! - **Closed solids only.** The stock mesh is partitioned into edge-connected
//!   components and verified as closed, outward-oriented 2-manifolds before any
//!   column may be capped (`scan_hidden_solid::verified_components`). An open
//!   shell (including side-walls without caps), a non-manifold edge, a flipped
//!   facet, or a non-positive volume component fails closed to `None` so the
//!   conservative ball-distance verdict stands.
//! - **Union across components.** Each verified component's ray crossings are
//!   paired independently and combined by 1-D interval union inside `(hi, roof)`
//!   so overlapping stock bodies never cancel material.
//! - **Whole-cell occupancy.** Any stock triangle whose XY footprint intersects
//!   a sampled cell `[x0, x1] x [y0, y1]` away from the cell center produces an
//!   interior witness `(wx, wy)` inside `triangle_xy ∩ cell_xy`, so narrow ribs
//!   standing between sample centers are never treated as empty space.

use super::dexel::fy0;
use super::scan_hidden::{ScanBudget, Span, Stop};
use super::scan_hidden_scope::{BoundaryScope, tri_scope_witness};
use super::scan_hidden_solid::{
    StockClaim, cell_witness, intervals_length, subtract_part_intervals, union_intervals,
    verified_components,
};

use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::solid_rest::{Claim, Crossings, crossings_from_claims, plane_claim};

/// Per-cell stock center claims and off-center cell witnesses for one row band.
pub(super) struct StockBins {
    claims: Vec<Vec<StockClaim>>,
    witnesses: Vec<Vec<(f64, f64)>>,
}

/// Verified closed-solid stock mesh indexed against the hidden-rest lattice.
pub(super) struct StockGrid<'a> {
    facets: &'a [Triangle],
    comp: Vec<u32>,
    spans: Vec<Span>,
}

impl<'a> StockGrid<'a> {
    /// Build a stock grid only when `facets` passes closed-solid verification.
    pub(super) fn new(
        facets: &'a [Triangle],
        (x0, y0, cell): (f64, f64, f64),
        nx: usize,
        ny: usize,
    ) -> Option<Self> {
        let comp = verified_components(facets)?;
        let spans = facets
            .iter()
            .map(|t| stock_span(t, (x0, y0, cell), nx, ny))
            .collect();
        Some(Self { facets, comp, spans })
    }

    pub(super) fn all_active(&self) -> Vec<usize> {
        (0..self.facets.len())
            .filter(|&k| self.spans[k].is_some())
            .collect()
    }

    pub(super) fn order_by_row(&self) -> Vec<usize> {
        let mut order = self.all_active();
        order.sort_by_key(|&k| self.spans[k].map_or(0, |s| s.2));
        order
    }

    pub(super) fn span(&self, k: usize) -> Span {
        self.spans.get(k).copied().flatten()
    }

    /// Add each row's stock plane claims and cell witnesses into `per_row`.
    pub(super) fn count_rows(
        &self,
        (x0, y0, cell): (f64, f64, f64),
        per_row: &mut [usize],
        total: &mut usize,
        budget: ScanBudget,
        work: &mut usize,
    ) -> Result<(), usize> {
        for (t, sp) in self.facets.iter().zip(&self.spans) {
            let Some((i0, i1, j0, j1)) = *sp else { continue };
            for (iy, row) in per_row.iter_mut().enumerate().take(j1 + 1).skip(j0) {
                let ya = y0 + iy as f64 * cell;
                let cy = ya + 0.5 * cell;
                for ix in i0..=i1 {
                    *work = work.saturating_add(1);
                    let xa = x0 + ix as f64 * cell;
                    let cx = xa + 0.5 * cell;
                    if plane_claim(&t.a, &t.b, &t.c, cx, cy).is_some()
                        || cell_witness(&t.a, &t.b, &t.c, xa, ya, xa + cell, ya + cell).is_some()
                    {
                        *row += 1;
                        *total += 1;
                    }
                }
                if *work > budget.work {
                    return Err(*total);
                }
            }
        }
        Ok(())
    }

    /// Bin `active` stock facets over rows `ja..jb` into center claims and cell witnesses.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bin_rows(
        &self,
        active: &[usize],
        (x0, y0, cell): (f64, f64, f64),
        nx: usize,
        (ja, jb): (usize, usize),
        budget: ScanBudget,
        claims: &mut usize,
        work: &mut usize,
    ) -> Result<StockBins, Stop> {
        let len = nx * (jb - ja);
        let mut claims_bins: Vec<Vec<StockClaim>> = (0..len).map(|_| Vec::new()).collect();
        let mut witness_bins: Vec<Vec<(f64, f64)>> = (0..len).map(|_| Vec::new()).collect();
        for &k in active {
            let (Some(t), Some(&cid), Some(Some((i0, i1, j0, j1)))) =
                (self.facets.get(k), self.comp.get(k), self.spans.get(k))
            else {
                continue;
            };
            for iy in (*j0).max(ja)..=(*j1).min(jb.saturating_sub(1)) {
                let ya = y0 + iy as f64 * cell;
                let cy = ya + 0.5 * cell;
                for ix in *i0..=*i1 {
                    *work = work.saturating_add(1);
                    let xa = x0 + ix as f64 * cell;
                    let cx = xa + 0.5 * cell;
                    let idx = ix + (iy - ja) * nx;
                    if let Some(claim) = plane_claim(&t.a, &t.b, &t.c, cx, cy) {
                        claims_bins[idx].push(StockClaim { comp: cid, claim });
                        *claims += 1;
                    } else if let Some(w) =
                        cell_witness(&t.a, &t.b, &t.c, xa, ya, xa + cell, ya + cell)
                    {
                        witness_bins[idx].push(w);
                        *claims += 1;
                    } else {
                        continue;
                    }
                    if *claims > budget.claims {
                        return Err(Stop::Claims);
                    }
                }
                if *work > budget.work {
                    return Err(Stop::Work(*claims));
                }
            }
        }
        Ok(StockBins { claims: claims_bins, witnesses: witness_bins })
    }

    /// Maximum stock Z-thickness standing in the open recess `(hi, roof)` over
    /// cell `(ix, iy)` (center ray and any off-center cell witnesses minus part
    /// material), plus an in-scope witness point when `boundary` is set.
    /// Returns `None` if `roof` is non-finite or any component is open.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn recess_thickness(
        &self,
        bins: &StockBins,
        idx: usize,
        (ix, iy): (usize, usize),
        (hi, roof): (f64, f64),
        part_facets: &[Triangle],
        part_spans: &[Span],
        part_active: &[usize],
        stock_active: &[usize],
        boundary: Option<&BoundaryScope<'_>>,
        work: &mut usize,
    ) -> Option<(f64, Option<(f64, f64)>)> {
        let max_recess = (roof - hi).max(0.0);
        let mut cap = 0.0f64;
        let mut best_pt: Option<(f64, f64)> = boundary.and_then(|b| b.witnesses.first().copied());
        let use_center = boundary.is_none_or(|b| b.center_in);
        if use_center {
            let center_iv = union_intervals(&bins.claims[idx], hi, roof)?;
            cap = intervals_length(&center_iv);
            if boundary.is_some() && cap > 0.0 {
                best_pt = None;
            }
        }
        if max_recess == 0.0 || cap >= max_recess {
            return Some((cap, best_pt));
        }
        if boundary.is_none() && bins.witnesses[idx].is_empty() {
            return Some((cap, None));
        }
        let mut s_claims: Vec<StockClaim> = Vec::new();
        let mut p_claims: Vec<Claim> = Vec::new();
        let mut eval_pt = |wx: f64, wy: f64, cap: &mut f64, best_pt: &mut Option<(f64, f64)>| -> Option<()> {
            s_claims.clear();
            for &k in stock_active {
                *work = work.saturating_add(1);
                if span_contains(self.spans[k], ix, iy) {
                    let t = &self.facets[k];
                    if let Some(claim) = plane_claim(&t.a, &t.b, &t.c, wx, wy) {
                        s_claims.push(StockClaim { comp: self.comp[k], claim });
                    }
                }
            }
            let stock_iv = union_intervals(&s_claims, hi, roof)?;
            if stock_iv.is_empty() {
                return Some(());
            }
            p_claims.clear();
            for &k in part_active {
                *work = work.saturating_add(1);
                if span_contains(part_spans[k], ix, iy) {
                    let t = &part_facets[k];
                    if let Some(claim) = plane_claim(&t.a, &t.b, &t.c, wx, wy) {
                        p_claims.push(claim);
                    }
                }
            }
            let w_thick = match crossings_from_claims(&p_claims) {
                Crossings::Paired(pz) => subtract_part_intervals(&stock_iv, &pz),
                Crossings::Open { .. } => intervals_length(&stock_iv),
            };
            if w_thick > *cap {
                *cap = w_thick;
                // No scope: keep main's cell-centre cutter check. A witness
                // point here would pair the thickest stock with one witness,
                // and a nearer witness hides one the tool missed.
                if boundary.is_some() {
                    *best_pt = Some((wx, wy));
                }
            }
            Some(())
        };
        for &(wx, wy) in &bins.witnesses[idx] {
            if cap >= max_recess { break; }
            if boundary.is_none_or(|b| b.scope.contains(Point2::new(wx, wy))) {
                eval_pt(wx, wy, &mut cap, &mut best_pt)?;
            }
        }
        if let Some(bs) = boundary {
            for &(sx, sy) in bs.witnesses {
                if cap >= max_recess { break; }
                eval_pt(sx, sy, &mut cap, &mut best_pt)?;
            }
            for &k in stock_active {
                if cap >= max_recess { break; }
                if span_contains(self.spans[k], ix, iy)
                    && let Some((tx, ty)) = tri_scope_witness(&self.facets[k], bs.sub, bs.sub_bounds)
                {
                    eval_pt(tx, ty, &mut cap, &mut best_pt)?;
                }
            }
        }
        Some((cap, best_pt))
    }
}

fn span_contains(sp: Span, ix: usize, iy: usize) -> bool {
    sp.is_some_and(|(i0, i1, j0, j1)| ix >= i0 && ix <= i1 && iy >= j0 && iy <= j1)
}

/// Column span of a stock facet on the part lattice; `None` if non-finite or wholly outside.
fn stock_span(t: &Triangle, (x0, y0, cell): (f64, f64, f64), nx: usize, ny: usize) -> Span {
    let (a, b, c) = (t.a, t.b, t.c);
    if !(a.is_finite() && b.is_finite() && c.is_finite()) {
        return None;
    }
    let fx = |v: f64| ((v - x0) / cell).floor();
    let fmin_x = fx(a.x.min(b.x).min(c.x));
    let fmax_x = fx(a.x.max(b.x).max(c.x));
    let fmin_y = fy0(a.y.min(b.y).min(c.y), y0, cell);
    let fmax_y = fy0(a.y.max(b.y).max(c.y), y0, cell);
    if fmax_x < 0.0 || fmin_x >= nx as f64 || fmax_y < 0.0 || fmin_y >= ny as f64 {
        return None;
    }
    let i0 = fmin_x.max(0.0) as usize;
    let i1 = fmax_x.clamp(0.0, nx as f64 - 1.0) as usize;
    let j0 = fmin_y.max(0.0) as usize;
    let j1 = fmax_y.clamp(0.0, ny as f64 - 1.0) as usize;
    (i0 < nx && j0 < ny && i0 <= i1 && j0 <= j1).then_some((i0, i1, j0, j1))
}

#[cfg(test)]
mod tests {
    use super::super::kernel::part_surface;
    use super::super::scan_hidden::{ScanBudget, hidden_rest};
    use crate::geometry::{Point3, Triangle};

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    fn box_tris(lo: Point3, hi: Point3) -> Vec<Triangle> {
        let (x0, y0, z0, x1, y1, z1) = (lo.x, lo.y, lo.z, hi.x, hi.y, hi.z);
        let quad = |q: [Point3; 4]| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
        let mut f = Vec::new();
        f.extend(quad([p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)]));
        f.extend(quad([p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0)]));
        f.extend(quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)]));
        f.extend(quad([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)]));
        f.extend(quad([p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)]));
        f.extend(quad([p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)]));
        f
    }

    #[test]
    fn banded_hidden_rest_with_stock_matches_whole_lattice_bit_for_bit() {
        let mut part = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
        part.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.0)));
        let mut stock = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.7));
        stock.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.3)));
        let segs = vec![(p(-8.0, 0.0, 13.0), p(8.0, 0.0, 13.0))];
        let arcs = vec![None];
        let (x0, y0, cell, nx, ny) = (-9.0, -9.0, 0.5, 36, 36);
        let top = part_surface(&part, x0, y0, cell, nx, ny);
        let whole = hidden_rest(
            &part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, 0.04,
            ScanBudget::SHIPPED, None, Some(&stock), None,
        )
        .expect("whole");
        let tight = ScanBudget { cells: 300, claims: 600, work: usize::MAX };
        let banded = hidden_rest(
            &part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, 0.04,
            tight, None, Some(&stock), None,
        )
        .expect("banded");
        assert!((whole.0 - 0.7).abs() < 1e-9, "residual thickness 0.7 mm, got {}", whole.0);
        assert_eq!(banded.0.to_bits(), whole.0.to_bits(), "bit-for-bit parity");
        assert_eq!((banded.1.x, banded.1.y), (whole.1.x, whole.1.y));
    }

    #[test]
    fn scoped_boundary_cell_catches_narrow_pick_and_filters_out_of_scope_witnesses() {
        use super::super::scan_hidden::HiddenRest;
        use crate::geo2d::{Loop, Point2, Region};
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| {
            Region::new(vec![Loop::new(vec![
                Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1),
            ]).expect("loop")]).expect("region")
        };
        let mut part = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
        part.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.0)));
        let segs = vec![(p(-8.0, 0.0, 13.0), p(8.0, 0.0, 13.0))];
        let arcs = vec![None];
        // Grid cell [0.0, 0.5] x [0.0, 0.5] has center (0.25, 0.25).
        let (x0, y0, cell, nx, ny) = (-1.0, -1.0, 0.5, 6, 6);
        let top = part_surface(&part, x0, y0, cell, nx, ny);

        // 1. Narrow 0.16 mm scope [0.02, 0.18] misses center (0.25, 0.25); narrow rib inside scope blocks.
        let narrow_scope = rect(0.02, -0.4, 0.18, 0.4);
        let mut rib_in = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
        rib_in.extend(box_tris(p(0.04, -0.4, 1.9), p(0.16, 0.4, 4.0)));
        let r1 = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, 0.04, ScanBudget::SHIPPED, None, Some(&rib_in), Some(&narrow_scope)).expect("judged");
        assert!(r1.0 > 1.5, "rib inside narrow off-center scope must report rest, got {}", r1.0);

        // 2. Full block stock with the same narrow off-center scope still reports rest via sub-scope witness.
        let full_stock = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 10.3));
        let r2 = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, 0.04, ScanBudget::SHIPPED, None, Some(&full_stock), Some(&narrow_scope)).expect("judged");
        assert!(r2.0 > 5.0, "full stock under narrow off-center scope must report rest, got {}", r2.0);

        // 3. Cell center (0.25, 0.25) inside scope [0.20, 0.48], but stock rib [0.04, 0.16] is outside scope -> 0.0.
        let other_half = rect(0.20, -0.4, 0.48, 0.4);
        let r3 = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, 0.04, ScanBudget::SHIPPED, None, Some(&rib_in), Some(&other_half)).expect("judged");
        assert_eq!(r3.0, 0.0, "out-of-scope witness in same cell must not trigger rest, got {}", r3.0);

        // 4. Empty scope fails closed with OverBudget (never silent 0.0).
        let empty = Region::empty();
        let r4 = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, 0.04, ScanBudget::SHIPPED, None, Some(&full_stock), Some(&empty));
        assert!(matches!(r4, Err(HiddenRest::OverBudget { .. })), "empty scope must fail closed, got {r4:?}");
    }

    #[test]
    fn unscope_tangent_rib_keeps_the_cell_centre_rest() {
        // No scope. The rib misses the cell centre (0.25, 0.25) and a
        // witness of that rib stands nearer the tangent pass. The pass
        // leaves 0.15 mm at the centre and reaches the witness. The
        // reading is the centre's, the same check as main.
        let mut part = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
        part.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.0)));
        let stock = box_tris(p(0.02, -0.4, 1.9), p(0.16, 0.4, 4.0));
        let (x0, y0, cell, nx, ny) = (-1.0, -1.0, 0.5, 6, 6);
        let top = part_surface(&part, x0, y0, cell, nx, ny);
        let path_x = 0.25 - (3.0 + 0.04 + 0.15);
        let segs = vec![(p(path_x, -2.0, 2.0), p(path_x, 2.0, 2.0))];
        let arcs = vec![None];
        let r = hidden_rest(
            &part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, 0.04,
            ScanBudget::SHIPPED, None, Some(&stock), None,
        )
        .expect("judged");
        assert!(
            r.0 > 0.12,
            "no-scope tangent rib must keep the cell-centre rest, got {}",
            r.0
        );
    }
}
