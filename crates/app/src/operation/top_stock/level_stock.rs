//! #6555 (S2): one reader of the stock at the start of an operation for the 2D depth ladders - the carried top (#1559), the lowered top (#5641) and the level read with its named reason - in place of three generator macros; our own design notes, no vendor material consulted.

use super::super::drill_prior::PriorCell;
use super::super::{Loop, Point2, Region, Triangle};
use crate::cl::Toolpath;
use crate::stock_sim::{LevelTop, Unproven};

/// What one generation knows about its stock, read once before the arms.
pub(in crate::operation) struct LevelStock<'a> {
    /// No 3+2 frame stands (a tilted plane's top is not a world-Z height).
    pub upright: bool,
    /// The setup's stock box is known.
    pub boxed: bool,
    /// The setup's stock facets, when declared (or carried).
    pub declared: Option<&'a [Triangle]>,
    /// The part's facets: the stock when none is declared.
    pub part: &'a [Triangle],
    /// The stock is analytic (a box or a carried grid), not a mesh.
    pub analytic: bool,
    /// The operation's Top (local Z).
    pub top: Option<f64>,
    pub tool_r: f64,
    /// Why the program ahead cannot be read, set by the job only when a
    /// cutting operation is ahead ([`Unproven`]).
    pub doubt: Option<Unproven>,
}

impl LevelStock<'_> {
    fn stock(&self) -> &[Triangle] {
        self.declared.unwrap_or(self.part)
    }

    /// #1559: the material standing over `region` above the Top, lowered
    /// by the program ahead (an analytic stock only).
    pub fn carried(&self, region: &Region, prior: &mut PriorCell) -> Option<f64> {
        if !(self.upright && self.boxed) {
            return None;
        }
        super::carried(self.top, region, self.stock(), self.analytic.then_some(prior))
    }

    /// #5641: only a readable prior over the whole cutting region can
    /// lower the stock top that chooses a 2D ladder's first level.
    pub fn remaining(&self, region: &Region, prior: &mut PriorCell) -> Option<f64> {
        if !(self.upright && self.analytic && self.boxed) {
            return None;
        }
        self.declared.and_then(|stock| super::remaining(region, stock, prior))
    }

    /// ...but only where the plain entry (`path`, generated with nothing
    /// carried) really dives into it: a rapid down under the material
    /// the program ahead left under the tool's disc. A finish whose entry
    /// falls through what an earlier op cleared keeps its path byte for
    /// byte; a carried op is generated a second time, by its arm.
    pub fn carry_need(&self, region: &Region, path: &Toolpath, prior: &mut PriorCell) -> Option<f64> {
        let m = self.carried(region, prior)?;
        super::dives_into(path, m, self.stock(), prior.get(), self.tool_r).then_some(m)
    }

    /// Whether [`Self::level`] can read anything: a cut is staged ahead,
    /// or the job named why it could not stage one.
    pub fn may_read(&self, prior: &PriorCell) -> bool {
        self.doubt.is_some() || prior.has_ahead()
    }

    /// #6555 (S2): the level read over `region` for an arm that did not
    /// read the program ahead before. `None` while no cutting operation
    /// is ahead (the arm keeps its stock top, byte for byte). Otherwise
    /// the read: a lowered top, or the raw top with its reason.
    pub fn level(&self, region: &Region, prior: &mut PriorCell) -> Option<LevelTop> {
        let doubt = match (&self.doubt, prior.has_ahead()) {
            // The job's reason (a tilted plane, a distrusted carry, a
            // program ahead that cannot be staged): a cut is ahead.
            (Some(why), _) => Some(why.clone()),
            (None, false) => return None,
            (None, true) if !(self.upright && self.boxed && self.analytic && self.declared.is_some()) => {
                Some(Unproven::MeshStockNoCover)
            }
            (None, true) => None,
        };
        let stock = self.stock();
        Some(prior.level_top(self.top, || super::regional_top(region, stock), region, doubt))
    }

    /// [`Self::level`] laid over one ladder: a read top replaces
    /// `stock_top` (levels only - never a motion height), and an
    /// unproven read pushes its note to `notes`. True when `stock_top`
    /// changed.
    pub fn lay(&self, region: &Region, prior: &mut PriorCell, stock_top: &mut Option<f64>, notes: &mut Vec<String>) -> bool {
        if !self.upright {
            // A tilted plane reads no grid; its frame's stock top says if
            // stock stands over the Top, and the job's reason is the note.
            if let (Some(why), Some(top), Some(z)) = (&self.doubt, self.top, *stock_top)
                && z > top + super::Z_TOL
            {
                notes.push(why.note(z));
            }
            return false;
        }
        match self.level(region, prior) {
            Some(LevelTop::Read(z)) if *stock_top != Some(z) => {
                *stock_top = Some(z);
                true
            }
            // The note names the top the ladder keeps.
            Some(LevelTop::Raw(z, why)) => {
                notes.push(why.note(stock_top.unwrap_or(z)));
                false
            }
            Some(_) => false,
            None => false,
        }
    }

    /// [`Self::lay`] over `region` grown by `grow` (a band the tool
    /// sweeps beside a chain): a larger region reads higher, never
    /// lower. A region that cannot be grown keeps `stock_top` (the raw
    /// stock, said in the log).
    pub fn lay_around(&self, region: &Region, grow: f64, prior: &mut PriorCell, stock_top: &mut Option<f64>, notes: &mut Vec<String>) -> bool {
        match region.offset(grow) {
            Ok(band) => self.lay(&band, prior, stock_top, notes),
            Err(e) => {
                tracing::warn!("the level read could not grow the region, the raw stock stands: {e}");
                if let Some(z) = self.level(region, prior).and_then(|r| r.top()) {
                    notes.push(Unproven::IncompleteCover.note(stock_top.unwrap_or(z)));
                }
                false
            }
        }
    }

    /// [`Self::lay`] over the box the tool sweeps along `path` (an open
    /// run, #6555 S2): every move's ends and each XY arc's full circle,
    /// grown by the tool's radius. A box reads higher than the band it
    /// holds, never lower. A path with an arc off the XY plane, or no
    /// move, is not read: `stock_top` stays, with a note when it matters.
    pub fn lay_over_path(&self, path: &Toolpath, prior: &mut PriorCell, stock_top: &mut Option<f64>, notes: &mut Vec<String>) -> bool {
        match swept_box(path, self.tool_r) {
            Some(band) => self.lay(&band, prior, stock_top, notes),
            None => {
                // No box: read nothing, but say it when stock stands over Top.
                if self.may_read(prior)
                    && let (Some(top), Some(z)) = (self.top, *stock_top)
                    && z > top + super::Z_TOL
                {
                    notes.push(Unproven::IncompleteCover.note(z));
                }
                false
            }
        }
    }
}

/// The XY box of `path` grown by `r`; `None` for an empty path, an arc
/// off the XY plane, or a box that cannot be built.
fn swept_box(path: &Toolpath, r: f64) -> Option<Region> {
    let (mut lo, mut hi) = (Point2::new(f64::INFINITY, f64::INFINITY), Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    let mut add = |x: f64, y: f64| {
        lo = Point2::new(lo.x.min(x), lo.y.min(y));
        hi = Point2::new(hi.x.max(x), hi.y.max(y));
    };
    for mv in &path.moves {
        add(mv.from.x, mv.from.y);
        add(mv.to.x, mv.to.y);
        if let Some(a) = &mv.arc {
            if a.plane != crate::cl::ArcPlane::Xy {
                return None;
            }
            let rad = (mv.from.x - a.center.x).hypot(mv.from.y - a.center.y);
            add(a.center.x - rad, a.center.y - rad);
            add(a.center.x + rad, a.center.y + rad);
        }
    }
    let (lo, hi) = (Point2::new(lo.x - r, lo.y - r), Point2::new(hi.x + r, hi.y + r));
    if !(lo.x.is_finite() && lo.y.is_finite() && hi.x.is_finite() && hi.y.is_finite() && lo.x < hi.x && lo.y < hi.y) {
        return None;
    }
    let pts = vec![lo, Point2::new(hi.x, lo.y), hi, Point2::new(lo.x, hi.y)];
    Region::new(vec![Loop::new(pts).ok()?]).ok()
}
