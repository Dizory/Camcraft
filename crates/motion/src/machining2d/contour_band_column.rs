//! A later finish band's way down on the bore side (#7587): the band goes
//! down in a column that an earlier band's cut opened to this level, and
//! moves out to its own pass start at depth, a short radial feed onto the
//! wall. It never flies an earlier band's helix again in air, and never
//! retracts for a second dive at its pass start. Provenance: the axial
//! entry into a cleared column and the radial lead onto the wall of
//! standard finishing practice (public machining handbooks); the laws are
//! this crate's (`plunge_law::column_cleared`, the verifier's crossing law
//! by `cross_prior`, the chord law). No vendor material consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::entry::chord_hits_plan;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::plunge_law::{CORE, column_cleared};

use super::arcs::ARC_FIT_TOL;
use super::chord_clear::chord_clears_on_lattice;
use super::contour_entry::Engage;
use super::contour_bore::BoreStep;
use super::cross_prior::seg_crosses_prior;
use super::descent::Lvl;
use super::descent_dive::feed_down_over;

/// The note of a later band that takes this way down (one for each band).
pub(super) const OPENED_COLUMN_NOTE: &str = "entry: a later finish band goes down in the column an earlier band cut \
     and feeds out to its pass start at depth - no second helix, no dive at the pass start";

/// A plane height slack (mm): a feed on the level's own plane.
const SAME_Z: f64 = 1e-9;

/// How many of the nearest sites are tried, at most.
const TRIES: usize = 16;

/// How far (mm) the site stands off the earlier cut toward the pass start,
/// so the link only rests on that cut and never crosses it.
const OFF_CUT: f64 = 1e-6;

/// Post the way down of a later band onto `(e2, z)` from the plane `tz`:
/// a site on an earlier band's feed at this very level, at most the tool's
/// cleared reach (`plunge_law::CORE`) from the pass start, whose link to the
/// pass start stays in the band's center, crosses no earlier feed and none
/// of the band's own planned paths. Over it, a rapid, the feed down from the
/// level's start plane, then the link at the lead-in feed. `None` (nothing
/// posted) for the first band, or where no site proves out.
pub(super) fn opened_column_entry(b: &mut PathBuilder, eng: &Engage, s: &BoreStep, lvl: &Lvl) -> Option<Point2> {
    let Engage { p, center, m, prior, .. } = *eng;
    if prior.is_empty() || !(s.e2.x.is_finite() && s.e2.y.is_finite() && s.z.is_finite()) {
        return None;
    }
    let (e2, z) = (s.e2, s.z);
    let reach = m.tool_r() * (1.0 - CORE);
    if !(reach.is_finite() && reach > 0.0) {
        return None;
    }
    // The nearest point of each earlier feed chord cut on this plane.
    let mut sites: Vec<(f64, Point2)> = prior
        .iter()
        .filter(|mv| mv.kind == MoveKind::Feed && (mv.from.z - z).abs() <= SAME_Z && (mv.to.z - z).abs() <= SAME_Z)
        .flat_map(|mv| mv.chords(ARC_FIT_TOL))
        .filter_map(|(a, c)| {
            let q = nearest_on(a, c, e2);
            let d = dist(q, e2);
            (d.is_finite() && d <= reach).then_some((d, q))
        })
        .collect();
    sites.sort_by(|x, y| x.0.total_cmp(&y.0));
    // A site within a rounding of the pass start is the pass start itself.
    // The crossing laws read the link without a rounding at each end: its
    // start rests on the earlier cut, its end on the band's own ring.
    let site = sites.into_iter().take(TRIES).map(|(d, q)| off_cut(q, e2, d)).find(|&q| {
        let (u, v) = (off_cut(q, e2, dist(q, e2)), off_cut(e2, q, dist(q, e2)));
        column_cleared(prior, q, z, m.tool_r())
            && chord_clears_on_lattice(center, q, e2)
            && !chord_hits_plan(u, v, lvl.passes)
            && !seg_crosses_prior(u, v, z, z, prior)
            && !seg_crosses_prior(u, v, z, z, b.moves())
    })?;
    let cur = b.at();
    if cur.x != site.x || cur.y != site.y {
        b.push(MoveKind::Rapid, Point3::new(site.x, site.y, s.tz), None);
    }
    b.note_once(OPENED_COLUMN_NOTE);
    // The column is open to `z` (an earlier band cut it there), so the
    // feed down cuts no stock: no plunge law over it (#5438's signal).
    let a = &p.links.approach;
    feed_down_over(b, site, z, lvl.mat_top, m, a.plunge(p.plunge_feed), false);
    if site == e2 {
        return None;
    }
    b.push(MoveKind::Feed, Point3::new(e2.x, e2.y, z), Some(a.lead_feed(p.feed)));
    Some(site)
}

/// `q` moved `OFF_CUT` toward `e` (it is `d` from it), so a link from it
/// rests on the cut through `q` and never crosses it by a rounding; `e`
/// itself where the two are a rounding apart.
fn off_cut(q: Point2, e: Point2, d: f64) -> Point2 {
    if d <= OFF_CUT * 2.0 {
        return e;
    }
    let t = OFF_CUT / d;
    Point2::new(q.x + (e.x - q.x) * t, q.y + (e.y - q.y) * t)
}

/// The point of the segment `a -> c` nearest to `q`.
fn nearest_on(a: Point2, c: Point2, q: Point2) -> Point2 {
    let (dx, dy) = (c.x - a.x, c.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 && l2.is_finite() { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    Point2::new(a.x + dx * t, a.y + dy * t)
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}
