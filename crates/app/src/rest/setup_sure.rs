//! #7236: the sure grid of the operations ahead in a carried setup - the stock that entered the setup read uncut, bounded per whole cell, then cut by the sure law of `sure.rs`; our own design notes (an upper bound of the material stays an upper bound when cuts are left out), no vendor material consulted.
//!
//! [`PriorPlan::simulate_sure`] refuses a carried stock: the cuts of the
//! earlier setups are read on the carried lattice at the cell centre, so
//! they are no proof of air. This grid leaves those cuts out. It starts
//! from the stock that entered the consumer's setup, as if no earlier
//! setup had cut it, so each column bounds the material from above, and
//! it lowers a column only where an operation ahead in the consumer's own
//! setup surely cut the whole cell. The air that the earlier setups made
//! is not credited: the grid keeps more stock than there is, never less.

use super::{Held, PriorPlan, atoms, nose_tips, stock_state};
use crate::stock_sim::{self, Dexel, SimOp};

impl PriorPlan {
    /// The grid the operations ahead in the consumer's setup surely cut
    /// over the stock that entered that setup read uncut. A plan that
    /// crosses no setup gives its sure grid ([`Self::simulate_sure`]). A
    /// carry that cannot be read, or a cut the sure law refuses, is an
    /// error: the caller reads it as unknown, the raw stock.
    pub fn simulate_setup_sure(&self) -> Result<Dexel, String> {
        let Some((_, own)) = self.carried.last() else {
            return self.simulate_sure();
        };
        let mut held = match &self.source {
            stock_state::Source::Batch(held) => held.as_ref().clone(),
            stock_state::Source::Chain(_) => return Err("a carried plan has no column chain".into()),
        };
        for (turn, _) in &self.carried {
            held = match held {
                Held::Carried(c) => Held::Carried(c.carry_through(turn)?),
                Held::Plain(_) => return Err("a plain prior stock cannot be carried between setups".into()),
            };
        }
        let mut dex = whole_cell_bound(&held.into_tops()?);
        let tips = nose_tips(own);
        let ops: Vec<SimOp> = atoms(own, &tips).iter().map(|(op, _)| *op).collect();
        stock_sim::simulate_sure(&mut dex, &ops).map_err(|e| e.to_string())?;
        Ok(dex)
    }
}

/// `src` with each column raised to the highest of the columns of its
/// 3 x 3 block: a top read at the cell centre bounds the material of its
/// whole cell from above only with its neighbours' reading. A column
/// beside one whose height is not a number is not a number: unknown,
/// never air.
pub(super) fn whole_cell_bound(src: &Dexel) -> Dexel {
    let mut out = src.clone();
    let (nx, ny) = (src.nx, src.ny);
    for iy in 0..ny {
        for ix in 0..nx {
            let mut top = f64::NEG_INFINITY;
            for jy in iy.saturating_sub(1)..=(iy + 1).min(ny - 1) {
                for jx in ix.saturating_sub(1)..=(ix + 1).min(nx - 1) {
                    let z = src.top_at(jx + jy * nx);
                    top = if z.is_nan() || top.is_nan() { f64::NAN } else { top.max(z) };
                }
            }
            let k = ix + iy * nx;
            if top.to_bits() != src.top_at(k).to_bits() {
                out.set(k, top);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Held, PriorPlan, stock_state, whole_cell_bound};
    use crate::stock_sim::{Body, CarriedStock, CarryTurn, Dexel, LatticeTurn};

    /// Review of #7435 (M3): the carried grid reads its tops at the cell
    /// centre, so a ridge narrower than one cell stands in one column
    /// only. `simulate_setup_sure` raises its neighbours to it; without
    /// the bound a plunge beside the ridge would read air.
    #[test]
    fn a_carried_setup_grid_bounds_each_whole_cell_by_its_neighbours() {
        let mut dex = Dexel::block(0.0, 0.0, 5.0, 5.0, 10.0, 1.0).expect("block");
        for k in 0..25 {
            dex.lower(k, 2.0);
        }
        dex.set(12, 10.0); // a one-column ridge at (2, 2)
        let raw: Vec<f64> = (0..25).map(|k| dex.top_at(k)).collect();
        let held = Held::Carried(CarriedStock::Column(Body::on_floor(dex, 0.0)));
        let plan = PriorPlan {
            source: stock_state::Source::Batch(Box::new(held)),
            ahead: Vec::new(),
            carried: vec![(CarryTurn::Lattice(LatticeTurn::IDENTITY), Vec::new())],
            box_xy: None,
        };
        let out = plan.simulate_setup_sure().expect("a readable carry");
        for (k, z) in raw.iter().enumerate() {
            assert!(out.top_at(k) >= *z, "column {k} is never lowered below its read top {z}: {}", out.top_at(k));
        }
        for k in [6, 7, 8, 11, 13, 16, 17, 18] {
            assert_eq!(out.top_at(k), 10.0, "column {k} beside the ridge is raised to it");
        }
        assert_eq!(out.top_at(0), 2.0, "a column two cells from the ridge keeps its own top");
    }

    #[test]
    fn a_column_takes_the_highest_of_its_block_and_an_unknown_spreads() {
        let mut dex = Dexel::block(0.0, 0.0, 5.0, 5.0, 10.0, 1.0).expect("block");
        for k in 0..25 {
            dex.set(k, 0.0);
        }
        dex.set(12, 7.0); // the centre column (2, 2)
        dex.set(4, f64::NAN); // the corner column (4, 0)
        let out = whole_cell_bound(&dex);
        assert_eq!(out.top_at(6), 7.0, "a neighbour of the high column is raised to it");
        assert_eq!(out.top_at(18), 7.0, "the far diagonal neighbour too");
        assert_eq!(out.top_at(20), 0.0, "a column two cells away keeps its own top");
        assert!(out.top_at(3).is_nan() && out.top_at(9).is_nan(), "an unknown column makes its block unknown");
        assert_eq!(out.top_at(24), 0.0, "the far corner's block holds no high column");
        assert_eq!(out.top_at(12), 7.0, "no column is lowered");
    }
}
