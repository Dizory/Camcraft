//! One pass of Rotary Guided (#6461): the grid row split at air into
//! solid runs, each run chorded by the shared chord walk
//! (`rotary_flow_pass::Walk`) through the same station oracle, every
//! station read for its contact side, every run read for radius
//! jumps, and the run oriented by the #6288 cut-sense law.
//!
//! Two guards keep the radial-pose argument true (the ball centre is
//! proved, the shank rides the radial above it):
//! - a pass never jumps in radius by more than the ball radius
//!   between neighbouring stations, nor within half a ball radius of
//!   axial travel: such a pass crosses a flight or drops into a flute,
//!   and would feed down a wall. It is refused by name at the station.
//!   A step the pass never comes back from (a steep end face or a
//!   shoulder, #7176) is no flight: the pass stops before it and the
//!   step and all past it are left uncut, named in the notes - the
//!   guard reads every station that is kept.
//! - a station whose nearest contact stands at or above the ball's
//!   equator about the radial is refused by name: the flank there is
//!   cut by the ball's side or the shank, which this pose cannot clear.
//!
//! Provenance: the chord walk and the radial push-out are the Rotary
//! Flow kernel's own (#2824); the equator and jump guards are
//! elementary ball geometry. Our own composition. No vendor material
//! consulted.

use std::ops::Range;

use crate::finishing3d::closest_pt_tri;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::rotary_flow_frame::station_radial;
use super::rotary_flow_pass::{PassOut, Walk};
use super::rotary_flow_sense::SenseCtx;
use super::rotary_guided_family::{Field, Row};
use super::rotary_guided_twist::KIND;

/// The least cosine, from the tool tip, a contact may stand at: below
/// it the contact is on the ball's equator (the sine of 0.06 degrees).
const CONTACT_FLOOR: f64 = 1e-3;

/// One walked pass: its solid runs in grid order, whether a span hit
/// the chord walk's depth cap, and how many single stations stood
/// alone between air (too short to cut, dropped).
pub(super) struct Walked {
    pub runs: Vec<Vec<Point3>>,
    pub capped: bool,
    pub lone: usize,
    /// Where the pass stops before a steep step (#7176).
    pub stops: Vec<Stop>,
}

/// The axial station of a centre.
fn along(f: &Field<'_>, c: Point3) -> f64 {
    (c - f.ax.origin).dot(f.ax.dir)
}

/// The refusal of a radius jump at centre `c` of pass `k`.
fn jump(f: &Field<'_>, k: usize, h: f64, c: Point3) -> GenError {
    GenError::invalid_at(
        format!(
            "{KIND}: pass {k} jumps {h:.3} mm in radius between neighbouring stations at axial \
             station {:.3} mm, more than the {:.3} mm ball radius - the pass crosses a flight or \
             drops into a flute; pick a guide that follows the flutes",
            along(f, c),
            f.r
        ),
        c,
    )
}

/// The touch band's reach: the ball radius plus twice the chord margin
/// (the push-out leaves one margin, the guard reads a second past it).
/// The one source of the guard's reach and of the station bins' axial
/// margin (`Field::new`), so the bins hold every facet the guard reads.
pub(super) fn touch_reach(r: f64, margin: f64) -> f64 {
    r + 2.0 * margin
}

/// Refuses the centre `c` of pass `k` when a part face touches the
/// ball - stands within the ball radius plus twice the chord margin
/// (the push-out leaves one margin) - at or above its equator about
/// the station radial.
pub(super) fn contact(f: &Field<'_>, c: Point3, k: usize) -> Result<(), GenError> {
    let v = along(f, c);
    let (facets, boxes) = f.near(v);
    let Some(u) = station_radial(f.ax, f.basis, c) else {
        return Ok(());
    };
    let reach = touch_reach(f.r, f.margin);
    let mut worst = 1.0f64;
    for (t, b) in facets.iter().zip(boxes) {
        if c.x + reach < b[0] || c.x - reach > b[3] || c.y + reach < b[1] || c.y - reach > b[4]
            || c.z + reach < b[2] || c.z - reach > b[5]
        {
            continue;
        }
        let d = closest_pt_tri(c, &[t.a, t.b, t.c]) - c;
        let l = d.dot(d).sqrt();
        if l > 1e-12 && l <= reach {
            worst = worst.min(-(d.x * u[0] + d.y * u[1] + d.z * u[2]) / l);
        }
    }
    let below = worst;
    if below < CONTACT_FLOOR {
        return Err(GenError::invalid_at(
            format!(
                "{KIND}: pass {k} touches the part at or above the ball's equator at axial \
                 station {v:.3} mm ({:.1} degrees from the tool tip) - the flank there is cut by \
                 the ball's side or the shank, which a radial pose cannot clear; finish this flank \
                 with another operation",
                below.clamp(-1.0, 1.0).acos().to_degrees()
            ),
            c,
        ));
    }
    Ok(())
}

/// Where pass `k` stops before a steep step (#7176): the axial station
/// of the last station it keeps, and the radius change of the step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stop {
    pub k: usize,
    pub v: f64,
    pub h: f64,
    /// The pass stops before the rotation axis, not a step: past it the
    /// ball would cross the axis, and nothing past that is cut.
    pub axis: bool,
}

/// The stations pass `k` keeps of a grid row whose radii are `rho`
/// (`None` in air, and where `crossed`: the ball would cross the axis
/// there), and where it stops (#7176). A jump of more than the
/// ball radius `r` between neighbouring solid stations whose low side
/// never comes back to within a ball radius of the step's top is an
/// end face (or a shoulder) the radial ball cannot follow: the pass
/// stops at the last station before it, and the whole low side - the
/// steep span and all past it - is left uncut. A jump the pass comes
/// back from crosses a flight or a flute: it is kept, for `guard_row`
/// to refuse. A crossing with only air and crossings past it, to one
/// end of the row, is that end of the pass: the pass stops at the last
/// station before it. Any other crossing is kept, for the read to
/// refuse. The kept stations are one range of the grid.
pub(super) fn stop_at_steps(
    r: f64,
    grid: &[f64],
    rho: &[Option<f64>],
    crossed: &[bool],
    k: usize,
) -> (Range<usize>, Vec<Stop>) {
    let n = rho.len().min(grid.len()).min(crossed.len());
    let over = |i: usize| crossed[i];
    // A crossing has no centre: it is no step and no height.
    let rho: Vec<Option<f64>> = (0..n).map(|i| if over(i) { None } else { rho[i] }).collect();
    // The highest solid radius at or before, and at or after, each
    // station (a NaN radius reads as no height: it never lowers a side).
    let mut before = vec![f64::NEG_INFINITY; n];
    let mut after = vec![f64::NEG_INFINITY; n];
    let mut m = f64::NEG_INFINITY;
    for i in 0..n {
        m = rho[i].map_or(m, |q| m.max(q));
        before[i] = m;
    }
    m = f64::NEG_INFINITY;
    for i in (0..n).rev() {
        m = rho[i].map_or(m, |q| m.max(q));
        after[i] = m;
    }
    let (mut first, mut last) = (0usize, n);
    let (mut lo, mut hi): (Option<Stop>, Option<Stop>) = (None, None);
    for i in 0..n.saturating_sub(1) {
        let (Some(a), Some(b)) = (rho[i], rho[i + 1]) else { continue };
        let h = (b - a).abs();
        // A NaN height is no step: it is kept, and the guard refuses it.
        if h.is_nan() || h <= r {
            continue;
        }
        let top = a.max(b);
        if b < a && after[i + 1] < top - r && i + 1 < last {
            last = i + 1;
            hi = Some(Stop { k, v: grid[i], h, axis: false });
        } else if a < b && before[i] < top - r && i + 1 > first {
            first = i + 1;
            lo = Some(Stop { k, v: grid[i + 1], h, axis: false });
        }
    }
    // The ends of the row that hold only air and crossings: the first
    // crossing of each such end ends the pass there, when the pass
    // keeps a station before it (a row of crossings stays refused).
    let bare = |i: usize| over(i) || rho[i].is_none();
    let tail = (0..n).rev().take_while(|&i| bare(i)).filter(|&i| over(i)).last();
    if let Some(p) = tail.filter(|&p| p < last)
        && let Some(i) = (first..p).rev().find(|&i| rho[i].is_some())
    {
        last = p;
        hi = Some(Stop { k, v: grid[i], h: 0.0, axis: true });
    }
    let head = (0..n).take_while(|&i| bare(i)).filter(|&i| over(i)).last();
    if let Some(p) = head.filter(|&p| p + 1 > first)
        && let Some(i) = (p + 1..last).find(|&i| rho[i].is_some())
    {
        first = p + 1;
        lo = Some(Stop { k, v: grid[i], h: 0.0, axis: true });
    }
    (first..last.max(first), lo.into_iter().chain(hi).collect())
}

/// The notes of the passes stopped before a steep step or the axis
/// (#7176): how many, where, and each of the first few.
pub(super) fn stop_notes(f: &Field<'_>, stops: &[Stop]) -> Vec<String> {
    const SHOWN: usize = 6;
    let list = |axis: bool| -> Option<(usize, f64, f64, String)> {
        let some: Vec<&Stop> = stops.iter().filter(|s| s.axis == axis).collect();
        let first = some.first()?;
        let (lo, hi) = some.iter().fold((first.v, first.v), |(a, b), s| (a.min(s.v), b.max(s.v)));
        let each: Vec<String> = some
            .iter()
            .take(SHOWN)
            .map(|s| match axis {
                true => format!("pass {} at {:.3} mm", s.k, s.v),
                false => format!("pass {} at {:.3} mm ({:.3} mm)", s.k, s.v, s.h),
            })
            .collect();
        let more = some.len().saturating_sub(SHOWN);
        let more = if more > 0 { format!(", and {more} more") } else { String::new() };
        Some((some.len(), lo, hi, format!("{}{more}", each.join(", "))))
    };
    let mut out = Vec::new();
    if let Some((n, lo, hi, each)) = list(false) {
        out.push(format!(
            "{KIND}: {n} pass end(s) stop before a steep end face or wall, where the radius changes by \
             more than the {:.3} mm ball radius between neighbouring stations and never comes back - the \
             radial ball cannot follow it, so the steep span and all past it are left uncut; the stops \
             stand at axial stations {lo:.3} to {hi:.3} mm: {each}; finish that face with another \
             operation",
            f.r
        ));
    }
    if let Some((n, lo, hi, each)) = list(true) {
        out.push(format!(
            "{KIND}: {n} pass end(s) stop where the end of the part is thinner than the ball - past them \
             the ball would cross the rotation axis, and the end past them is left uncut; the stops \
             stand at axial stations {lo:.3} to {hi:.3} mm: {each}"
        ));
    }
    out
}

/// The guards over pass `k`'s grid `row`: no radius jump between
/// neighbouring solid stations, no contact at or above the equator.
pub(super) fn guard_row(f: &Field<'_>, row: &Row, k: usize) -> Result<(), GenError> {
    for w in row.windows(2) {
        if let (Some(a), Some(b)) = (w[0], w[1]) {
            let h = (f.rho(b) - f.rho(a)).abs();
            // A NaN height is no proof: it fails closed, refused.
            if h.is_nan() || h > f.r {
                return Err(jump(f, k, h, b));
            }
        }
    }
    row.iter().flatten().try_for_each(|&c| contact(f, c, k))
}

/// Pass `k` (1-based) at offset `off`: its grid `row` (guarded) split at
/// air, each run chorded within `tol` against the whole model, every
/// walked station guarded for contact and every run for jumps.
pub(super) fn walk_pass(
    f: &Field<'_>,
    off: f64,
    row: &Row,
    k: usize,
    tol: f64,
    model: (&[Triangle], &[[f64; 6]]),
) -> Result<Walked, GenError> {
    // The row is already stopped short of its steep steps (`Field::row`).
    let stops = f.row_stops(off, k)?.1;
    let mut out = Walked { runs: Vec::new(), capped: false, lone: 0, stops };
    let mut j = 0;
    while j < row.len() {
        if row[j].is_none() {
            j += 1;
            continue;
        }
        let j0 = j;
        while j + 1 < row.len() && row[j + 1].is_some() {
            j += 1;
        }
        let j1 = j;
        j += 1;
        if j1 == j0 {
            out.lone += 1;
            continue;
        }
        let run: Vec<Point3> = row[j0..=j1].iter().flatten().copied().collect();
        let at = |v: f64| -> Result<Point3, GenError> {
            let c = f.ball(v, f.twist.phi(v) + off)?.ok_or_else(|| {
                GenError::Invalid(format!(
                    "{KIND}: pass {k} meets air inside a span at axial station {v:.3} mm - the \
                     model has a gap narrower than the station spacing there; repair the model"
                ))
            })?;
            contact(f, c, k)?;
            Ok(c)
        };
        let what = format!("{KIND}: pass {k}");
        let walk = Walk { at: &at, facets: model.0, boxes: model.1, r: f.r, tol, what: &what, kind: KIND };
        let mut po = PassOut { centers: vec![run[0]], depth_capped: false };
        for (i, w) in run.windows(2).enumerate() {
            walk.flatten(f.grid[j0 + i], w[0], f.grid[j0 + i + 1], w[1], 0, &mut po)?;
        }
        refuse_window_jump(f, k, &po.centers)?;
        out.capped |= po.depth_capped;
        out.runs.push(po.centers);
    }
    Ok(out)
}

/// The jump law over the walked centres: no two within half a ball
/// radius of axial travel differ in radius by more than the ball radius.
fn refuse_window_jump(f: &Field<'_>, k: usize, cs: &[Point3]) -> Result<(), GenError> {
    let read: Vec<(f64, f64)> = cs.iter().map(|&c| (along(f, c), f.rho(c))).collect();
    for (i, &(v0, r0)) in read.iter().enumerate() {
        for (j, &(v1, r1)) in read.iter().enumerate().skip(i + 1) {
            if (v1 - v0).abs() > 0.5 * f.r {
                break;
            }
            let h = (r1 - r0).abs();
            if h.is_nan() || h > f.r {
                return Err(jump(f, k, h, cs[j]));
            }
        }
    }
    Ok(())
}

/// Orients pass `k`'s runs by the #6288 law: each run read walked as
/// generated and reversed when its sense is not the one `climb` asks
/// for; the run order follows the walk. A run with no sense is
/// refused by name.
pub(super) fn orient(ctx: &SenseCtx<'_>, runs: &mut [Vec<Point3>], climb: bool, k: usize) -> Result<(), GenError> {
    let mut turned = false;
    for (i, run) in runs.iter_mut().enumerate() {
        let at = run.first().copied().unwrap_or(ctx.ax.origin);
        let got = ctx.climb_as_walked(run).ok_or_else(|| {
            GenError::invalid_at(
                format!(
                    "{KIND}: pass {k} states no cut sense - its travel neither crosses the passes' \
                     advance nor turns the cutter's edge against the part, so climb or \
                     conventional cannot be set"
                ),
                at,
            )
        })?;
        if got != climb {
            run.reverse();
        }
        if i == 0 {
            turned = got != climb;
        }
    }
    if turned {
        runs.reverse();
    }
    Ok(())
}

#[cfg(test)]
#[path = "rotary_guided_pass/rotary_guided_pass_tests.rs"]
mod tests;
