//! #7104: block maxima of the prior grid's column tops, so the prior
//! acquittal of law (c) can clear a wide band's disc with a few block
//! reads before it reads the disc cell by cell (`prior::prior_surface`).
//!
//! Provenance: a block (tile) maximum is the coarse level of the common
//! max-pyramid; our own code, no vendor material.
//!
//! The bound is an upper bound of `prior_surface(dex, q, r)` and is given
//! only where that reading is a number: q's own cell is a column (so the
//! reading starts from a column) and no block it covers holds a top that
//! is not a number (NaN is read as +inf, which clears nothing). A band
//! over the bound is over the reading, so the acquittal is the same; a
//! band under it is read cell by cell, as before.

use crate::geo2d::Point2;
use crate::stock_sim::Columns;

/// The block side in cells.
const B: usize = 8;

/// The highest column top of each `B` x `B` block of the column grid.
pub(super) struct BlockMax {
    nbx: usize,
    max: Vec<f64>,
}

impl BlockMax {
    /// Only the grid arm, whose tops are stored (the field arm marches
    /// each column: building the blocks would cost every march).
    pub(super) fn new(dex: &Columns<'_>) -> Option<Self> {
        dex.grid()?;
        let (nx, ny) = (dex.nx(), dex.ny());
        let (nbx, nby) = (nx.div_ceil(B), ny.div_ceil(B));
        let mut max = vec![f64::NEG_INFINITY; nbx.checked_mul(nby)?];
        for iy in 0..ny {
            for ix in 0..nx {
                let z = dex.top_at(ix, iy);
                let z = if z.is_nan() { f64::INFINITY } else { z };
                if let Some(m) = max.get_mut(iy / B * nbx + ix / B) {
                    *m = m.max(z);
                }
            }
        }
        Some(Self { nbx, max })
    }

    /// An upper bound of `prior_surface(dex, q, r)`, or `None` where that
    /// reading may not be a number. The cell range is the one the reading
    /// visits (cell centres within `r` plus half a cell of `q`).
    pub(super) fn bound(&self, dex: &Columns<'_>, q: Point2, r: f64) -> Option<f64> {
        let cell = dex.cell();
        if !(r.is_finite() && r >= 0.0 && cell > 0.0) {
            return None;
        }
        let (qx, qy) = dex.col(q)?;
        let o = dex.origin();
        let rr = r + cell * 0.5;
        let lo = |v: f64, o: f64| ((v - rr - o) / cell).floor().max(0.0) as usize;
        let hi = |v: f64, o: f64, n: usize| (((v + rr - o) / cell).ceil().min(n as f64) as usize).max(1);
        let (ix0, ix1) = (lo(q.x, o.x).min(qx), hi(q.x, o.x, dex.nx()).max(qx + 1));
        let (iy0, iy1) = (lo(q.y, o.y).min(qy), hi(q.y, o.y, dex.ny()).max(qy + 1));
        let mut top = f64::NEG_INFINITY;
        for by in iy0 / B..=(iy1 - 1) / B {
            for bx in ix0 / B..=(ix1 - 1) / B {
                top = top.max(*self.max.get(by * self.nbx + bx)?);
            }
        }
        top.is_finite().then_some(top)
    }
}

#[cfg(test)]
mod tests {
    use super::BlockMax;
    use crate::geo2d::Point2;
    use crate::stock_sim::{Columns, Dexel};
    use crate::verify::prior::prior_surface;

    /// A rough floor: every column at its own height, one NaN-free grid.
    fn rough() -> Dexel {
        let mut d = match Dexel::block(-20.0, -10.0, 23.0, 17.0, 25.0, 0.3) {
            Ok(d) => d,
            Err(e) => panic!("block: {e:?}"),
        };
        for iy in 0..d.ny {
            for ix in 0..d.nx {
                let c = d.center(ix, iy);
                let z = 10.0 + 5.0 * (c.x * 0.37).sin() * (c.y * 0.21).cos() + 0.001 * (ix * 7 % 13) as f64;
                if let Some(k) = d.col(c) {
                    d.lower(k, z);
                }
            }
        }
        d
    }

    /// Where the bound is given, the reading is a number and never above it;
    /// where a band clears the bound it clears the reading (the acquittal's
    /// test), on the grid's edges and past them too.
    #[test]
    fn the_block_bound_is_never_under_the_disc_reading() {
        let d = rough();
        let dex = Columns::of_grid(&d);
        let Some(b) = BlockMax::new(&dex) else { panic!("a grid has blocks") };
        let (mut given, mut tight) = (0usize, 0usize);
        for k in 0..4000u32 {
            let t = f64::from(k);
            let q = Point2::new(-24.0 + (t * 0.618_034).fract() * 52.0, -14.0 + (t * 0.414_214).fract() * 36.0);
            let r = [0.0, 0.1, 1.6, 5.0, 16.0][k as usize % 5];
            let Some(u) = b.bound(&dex, q, r) else { continue };
            given += 1;
            let Some(top) = prior_surface(&dex, q, r) else { panic!("bound {u} where the reading is none, {q:?} r {r}") };
            assert!(top <= u, "reading {top} over bound {u} at {q:?} r {r}");
            tight += usize::from(u - top < 0.5);
        }
        assert!(given > 2000 && tight > given / 4, "the bound is given and useful: {given} {tight}");
    }
}
