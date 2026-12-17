//! Frame and cut height for naming the cell already selected by the post verdict.
//! Provenance: the existing carried-grid fold and two-face verdict.

use std::ops::Range;

use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::{Deviation, Dexel};

pub(crate) struct GougeCell {
    pub at: Option<Point3>,
    pub frame: Option<String>,
    pub ops: Range<usize>,
    pub size: f64,
}

pub(crate) struct LeftGouges {
    dev: Deviation,
    pub cell: GougeCell,
}

impl LeftGouges {
    /// Only the counts and deepest point fold across different lattices.
    /// The point keeps its original frame and lattice size for naming.
    pub(super) fn fold_into(&self, dev: &mut Deviation) -> bool {
        fold(dev, &self.dev)
    }
}

fn fold(dev: &mut Deviation, left: &Deviation) -> bool {
    dev.gouge_cells += left.gouge_cells;
    dev.gouge_volume += left.gouge_volume;
    let wins = left.max_gouge > dev.max_gouge;
    if wins {
        dev.max_gouge = left.max_gouge;
        dev.max_gouge_at = left.max_gouge_at;
    }
    wins
}

pub(super) fn keep(left: &mut Option<LeftGouges>, dev: Deviation, frame: &Option<String>, ops: Range<usize>) {
    if dev.gouge_cells == 0 {
        return;
    }
    let cell = GougeCell { at: dev.max_gouge_at, frame: frame.clone(), ops, size: dev.cell };
    match left {
        Some(left) => {
            if fold(&mut left.dev, &dev) {
                left.cell = cell;
            }
        }
        None => *left = Some(LeftGouges { dev, cell }),
    }
}

/// A merged top/bottom column loses the face that supplied its depth.
/// Keep the underside candidates so naming can read a cut on that face
/// at its actual floor height. The diagnostic's position stays as printed
/// by the overcut measure.
#[derive(Default)]
pub(super) struct Underside(Vec<(usize, f64, f64)>);

impl Underside {
    pub(super) fn record(&mut self, dev: &Deviation, mirror: &Dexel) {
        if dev.gouge_cells > 0 {
            self.0.extend(dev.dev.iter().copied().enumerate()
                .filter(|&(_, v)| v < -dev.tol)
                .map(|(k, v)| (k, v, -mirror.top_at(k))));
        }
    }

    pub(super) fn point(&self, at: Point3, dev: &Deviation, display: &Dexel) -> Point3 {
        let Some(k) = display.col(Point2::new(at.x, at.y)) else { return at };
        let Ok(found) = self.0.binary_search_by_key(&k, |&(k, _, _)| k) else { return at };
        let (_, deviation, z) = self.0[found];
        if dev.dev.get(k) == Some(&deviation) && z.is_finite() {
            Point3::new(at.x, at.y, z)
        } else {
            at
        }
    }
}
