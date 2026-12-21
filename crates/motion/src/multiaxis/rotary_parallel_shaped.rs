//! Rotary Parallel with a flat end mill or a bull nose (#7523, slice 1).
//!
//! The kind plans its passes as BALL CENTRES (the swarf raster laid
//! along the axis, [`super::rotary_parallel_over_stated`]) and stands
//! the tool on the radial through each centre. A flat or bull-nose
//! cutter on that radial does not touch where the ball touches: on a
//! taper its rim rests on the high side, so the ball's tip would put
//! the flat face into the part - a silent gouge. Here every point the
//! ball program states is SEATED for the real cutter: it stays on the
//! radial line through its ball centre (the same station and azimuth,
//! the same pose) and moves out along that line by the cutter's drop
//! ([`super::rotary_shaped_drop`]) until no part of the cutter is
//! inside the mesh. A point already clear stays where it is; nothing
//! moves in. The tip the post writes then puts the contact - the face,
//! the rim or the corner, wherever the drop found it - on the surface.
//!
//! Between seated points a cut is split until it is PROVED never to
//! carry the cutter deeper than [`DEPTH`] (a fifth of the verifier's
//! 0.01 mm gouge tolerance) or the chord budget, if smaller, inside the
//! part, and, between two points in contact, its middle stands no
//! further than the chord budget from the seated middle. A move that
//! does not turn, or turns a little, is proved as swept cutters
//! ([`super::rotary_shaped_sweep`]); any other is sampled so densely
//! that no point of the cutter moves between samples further than the
//! margin the sample proved (half its radius where the cutter grown by
//! that much is clear, else a share of the depth where the cutter eroded
//! by the rest is clear). Where the seat JUMPS (the face reaching an
//! end face or a shoulder) no split converges: the piece left is cut as
//! a step, out along the lower end's radial, then across. A rapid is
//! proved the same way to stay wholly clear of the part, or refused by
//! name. The verifier sweeps the real cutter over the result (law (f),
//! `verify::posed_gouge`).
//!
//! What this slice does not prove for a flat or bull-nose tool is
//! refused by name before any planning: a part that is not round (the
//! wrap passes), a stock to leave, "Do not touch" items, a lead or lag
//! angle, picked faces, a radial Top/Bottom band, stock held past an
//! end of the model, and ramped entries.
//!
//! Provenance: drop-cutter seating along the tool axis from public CAM
//! literature; our own composition on this codebase's ball ladder. No
//! vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::finishing3d::Finish3DParams;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::radial::RadialHeights;
use super::retip::{along, radial_at, UP};
use super::rotary_parallel_shaped_refuse::{no, refuse};
pub use super::rotary_parallel_shaped_refuse::ShapedOptions;
use super::rotary_shaped_drop::{ShapedCutter, ShapedDrop};
use super::rotary_shaped_geom::{dist, lerp, p3, part_rho, perp, slerp};
use super::tilt::AxisControl;

pub(super) const KIND: &str = "Rotary Parallel";
/// The deepest split of one piece of a cut.
const MAX_DEPTH: u32 = 14;
/// The most moves a seated program may hold.
const MAX_MOVES: usize = 4_000_000;
/// A cut pose further than this from the radial is not the radial pose.
const RADIAL: f64 = 1e-9;
/// The deepest the proved moves may carry the cutter inside the part,
/// mm: a fifth of the verifier's gouge tolerance (0.01 mm), leaving the
/// rest for a model coarser than its surface.
const DEPTH: f64 = 0.002;
/// The most swept pieces a turning move is read in before it is sampled.
const MAX_PIECES: f64 = 32.0;
/// The most samples one move's proof may take.
const MAX_SAMPLES: usize = 1_000_000;

/// [`super::rotary_parallel_over_stated`] cut with the flat or bull-nose
/// `cut` (the params' `tool_diameter` is its diameter): the ball program,
/// every point seated for the real cutter. The options this slice does
/// not prove are refused by name first.
#[allow(clippy::too_many_arguments)]
pub fn rotary_parallel_shaped(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    picked: Option<&[Triangle]>,
    ax: Axis,
    p: &Finish3DParams,
    c: &AxisControl,
    radial: RadialHeights,
    (cut, o): (&ShapedCutter, ShapedOptions),
) -> Result<Toolpath, GenError> {
    if (cut.radius - p.tool_diameter * 0.5).abs() > 1e-9 {
        return Err(GenError::Invalid(format!("{KIND}: the cutter radius {} is not the planned tool's", cut.radius)));
    }
    refuse(cut, facets, stock, picked, &ax, p, c, (&radial, &o))?;
    let budget = p.chord_tolerance.filter(|t| t.is_finite() && *t > 0.0).unwrap_or(0.25 * p.tolerance);
    if !(budget.is_finite() && budget > 0.0) {
        return Err(GenError::Invalid(format!("{KIND}: the chord budget {budget} is not a positive length")));
    }
    let ball = super::rotary_parallel_over_stated(facets, stock, None, ax, p, c, radial)?;
    let drop = ShapedDrop::new(facets, &ax, cut)?;
    let seat = Seat { drop: &drop, ax: &ax, r: cut.radius, budget, cut, rho: part_rho(facets, &ax), depth: budget.min(DEPTH) };
    let mut out = seat.path(&ball)?;
    out.notes.push(format!(
        "{KIND}: cut with {} (diameter {:.3}, corner {:.3}) - each point of the ball passes is moved out along its \
         radial until the real cutter rests on the part; the rest it leaves is not measured yet",
        cut.name(),
        2.0 * cut.radius,
        cut.corner
    ));
    Ok(out)
}

/// One stated point: its ball centre, the tip emitted for it, and
/// whether the cutter rests on the part there.
#[derive(Clone, Copy, Debug)]
struct Pt {
    c: Point3,
    tip: Point3,
    pose: Point3,
    contact: bool,
}

pub(super) struct Seat<'a> {
    pub(super) drop: &'a ShapedDrop,
    pub(super) ax: &'a Axis,
    pub(super) r: f64,
    pub(super) budget: f64,
    pub(super) cut: &'a ShapedCutter,
    /// The part's largest radius about the axis.
    pub(super) rho: f64,
    /// The deepest a proved move may carry the cutter into the part.
    pub(super) depth: f64,
}

impl Seat<'_> {
    /// The radial at the ball centre `c`, refused on the axis line.
    fn radial(&self, i: usize, c: Point3) -> Result<Point3, GenError> {
        radial_at(self.ax, c).map(p3).ok_or_else(|| {
            GenError::Invalid(format!("{KIND} with {}: move {i} stands on the rotation axis, where no radial exists", self.cut.name()))
        })
    }

    /// The point seated for the ball centre `c`: the ball's tip on the
    /// radial, moved out by the cutter's lift when it is inside the part.
    fn at(&self, i: usize, c: Point3) -> Result<Pt, GenError> {
        let n = self.radial(i, c)?;
        let ball_tip = along(c, [n.x, n.y, n.z], -self.r);
        let lift = self.drop.lift_over(ball_tip, n, -self.budget)?;
        let t = lift.map_or(0.0, |l| l.max(0.0));
        Ok(Pt { c, tip: along(ball_tip, [n.x, n.y, n.z], t), pose: n, contact: lift.is_some() })
    }

    /// The seated program of the posed ball program `ball`.
    pub(super) fn path(&self, ball: &Toolpath) -> Result<Toolpath, GenError> {
        let mut moves: Vec<Move> = Vec::with_capacity(ball.moves.len() * 2);
        let mut end: Option<Pt> = None;
        for (i, m) in ball.moves.iter().enumerate() {
            if m.arc.is_some() {
                return Err(GenError::Invalid(format!("{KIND}: move {i} is an arc - the posed ball program states chords only")));
            }
            let pose = p3(m.axis.unwrap_or(UP));
            let c1 = along(m.to, [pose.x, pose.y, pose.z], self.r);
            let start = match end {
                Some(e) => e,
                None => Pt { c: along(m.from, [pose.x, pose.y, pose.z], self.r), tip: m.from, pose, contact: false },
            };
            if m.kind == MoveKind::Rapid {
                self.clear_rapid(i, &start, (m.to, pose))?;
                moves.push(Move { from: start.tip, ..*m });
                end = Some(Pt { c: c1, tip: m.to, pose, contact: false });
                continue;
            }
            if dist(pose, self.radial(i, c1)?) > RADIAL {
                return Err(no(self.cut, "a cut pose off the radial", "set lead and lag to 0"));
            }
            let last = self.at(i, c1)?;
            let mut pts = Vec::new();
            // Along one radial (a plunge, a lift) every point over the seat
            // is clear: no split ahead of the chord check.
            let d = c1 - start.c;
            let along_ray = dist(d, Point3::new(pose.x * d.dot(pose), pose.y * d.dot(pose), pose.z * d.dot(pose))) <= 1e-9;
            let n = if along_ray { 1 } else { (dist(start.c, c1) / (0.5 * self.r)).ceil().clamp(1.0, 1e6) as usize };
            let mut a = start;
            for k in 1..=n {
                let b = if k == n { last } else { self.at(i, lerp(start.c, c1, k as f64 / n as f64))? };
                self.piece(i, a, b, 0, &mut pts)?;
                a = b;
            }
            let mut from = start.tip;
            for q in pts {
                if dist(q.tip, from) <= 1e-12 {
                    continue;
                }
                moves.push(Move { from, to: q.tip, axis: Some([q.pose.x, q.pose.y, q.pose.z]), ..*m });
                from = q.tip;
            }
            if moves.len() > MAX_MOVES {
                return Err(GenError::Invalid(format!("{KIND} with {}: the seated program passes {MAX_MOVES} moves", self.cut.name())));
            }
            end = Some(Pt { tip: from, ..last });
        }
        let mut out = ball.clone();
        out.moves = moves;
        Ok(out)
    }

    /// Splits the cut `a..b` until its chord is proved (`march`) and,
    /// between two points in contact, its middle stands within the
    /// budget of the seated middle; pushes the points after `a`.
    fn piece(&self, i: usize, a: Pt, b: Pt, depth: u32, out: &mut Vec<Pt>) -> Result<(), GenError> {
        let m = self.at(i, lerp(a.c, b.c, 0.5))?;
        let off = a.contact && b.contact && dist(lerp(a.tip, b.tip, 0.5), m.tip) > self.budget;
        if !off && self.march((a.tip, a.pose), (b.tip, b.pose), 0.0)? {
            out.push(b);
            return Ok(());
        }
        if depth >= MAX_DEPTH {
            return self.step(i, a, b, out);
        }
        self.piece(i, a, m, depth + 1, out)?;
        self.piece(i, m, b, depth + 1, out)
    }

    /// A cut too short to split further that is still not proved: the
    /// seat jumps across it (the face reaching a shoulder or an end
    /// face). It is cut as a step: out along the lower end's own radial
    /// to the higher end's radius (clear: every height over a seat is
    /// clear), then across at that radius, which must be proved - or the
    /// move is refused by name.
    fn step(&self, i: usize, a: Pt, b: Pt, out: &mut Vec<Pt>) -> Result<(), GenError> {
        // Heights along each end's own pose: a tip past the axis (the ball
        // rolled over an end face) stands at a negative one.
        let height = |p: Pt| perp(self.ax, p.tip).dot(p.pose);
        let rise = height(b) - height(a);
        let up = |p: Pt, by: f64| Pt { tip: along(p.tip, [p.pose.x, p.pose.y, p.pose.z], by), contact: false, ..p };
        let (corner, leg) = if rise >= 0.0 { (up(a, rise), (up(a, rise), b)) } else { (up(b, -rise), (a, up(b, -rise))) };
        if !rise.is_finite() || !self.march((leg.0.tip, leg.0.pose), (leg.1.tip, leg.1.pose), 0.0)? {
            let at = lerp(a.tip, b.tip, 0.5);
            return Err(GenError::Invalid(format!(
                "{KIND} with {}: move {i} cannot be followed within the {:.4} mm chord budget near ({:.3}, {:.3}, {:.3})",
                self.cut.name(),
                self.budget,
                at.x,
                at.y,
                at.z
            )));
        }
        out.push(corner);
        out.push(b);
        Ok(())
    }

    /// Proves the straight move from `a` to `b` (tip, pose; the pose
    /// turning on its great circle) carries the cutter no deeper into the
    /// part than `depth - tier`. A move wholly past an end of the part is
    /// clear ([`ShapedDrop::past_an_end`]). A move that does not turn is
    /// read as one swept cutter ([`ShapedDrop::swept_clear`]); one that
    /// turns a little as a few swept pieces, each at its middle pose, the farthest any
    /// cutter point near the part stands off that pose (the lever times
    /// half the piece's turn) taken off the room. Otherwise the move is
    /// sampled: at each sample the cutter grown by half its radius is
    /// clear (then the next sample may stand that far on), or the cutter
    /// offset by `tier + s - depth` is, for `s` seven eighths or half the
    /// depth (then the next stands `s` on). No point of the cutter moves
    /// further than the step between samples - its tip's share of the
    /// travel plus the turn times the farthest cutter point that the step
    /// can carry into the part ([`Seat::lever`]). False at the first
    /// sample that fails.
    fn march(&self, (ta, pa): (Point3, Point3), (tb, pb): (Point3, Point3), tier: f64) -> Result<bool, GenError> {
        if self.drop.past_an_end(ta, tb) {
            return Ok(true);
        }
        // Without a turn the swept cutter is read whole.
        if dist(pa, pb) <= RADIAL {
            return self.drop.swept_clear(ta, tb, pa, (self.depth - tier).max(1e-9));
        }
        let grow = 0.5 * self.r;
        let turn = pa.dot(pb).clamp(-1.0, 1.0).acos();
        let room = self.depth - tier;
        if room > 0.0 {
            // A small turn: pieces each read as one swept cutter at the
            // piece's middle pose, the swing to its ends taken off the room.
            let lever = self.lever((ta, pa), (tb, pb), turn, self.depth);
            let k = (2.0 * lever * turn / room).ceil().max(1.0);
            if k <= MAX_PIECES {
                let swing = lever * turn / (2.0 * k);
                for j in 0..k as usize {
                    let (u0, u1) = (j as f64 / k, (j + 1) as f64 / k);
                    if !self.drop.swept_clear(lerp(ta, tb, u0), lerp(ta, tb, u1), slerp(pa, pb, 0.5 * (u0 + u1)), room - swing)? {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
        }
        let rate = |near: f64| dist(ta, tb) + self.lever((ta, pa), (tb, pb), turn, near) * turn;
        let (far, close) = (rate(grow), rate(self.depth));
        if !(far.is_finite() && close.is_finite()) {
            return Ok(false);
        }
        let mut u = 0.0f64;
        let mut samples = 0usize;
        // Near the part the grown cutter is not clear: it is asked again
        // only every few samples there.
        let mut near = 0u32;
        loop {
            let (tip, pose) = (lerp(ta, tb, u), slerp(pa, pb, u));
            let (step, rate) = if near == 0 && self.drop.clear_by(tip, pose, grow)? {
                (grow, far)
            } else if self.drop.clear_by(tip, pose, tier - 0.125 * self.depth)? {
                near = if near == 0 { 16 } else { near - 1 };
                (0.875 * self.depth, close)
            } else if self.drop.clear_by(tip, pose, tier - 0.5 * self.depth)? {
                near = if near == 0 { 16 } else { near - 1 };
                (0.5 * self.depth, close)
            } else {
                return Ok(false);
            };
            samples += 1;
            if u >= 1.0 || samples > MAX_SAMPLES {
                return Ok(u >= 1.0);
            }
            u = if rate > 0.0 { (u + step / rate).min(1.0) } else { 1.0 };
        }
    }

    /// The farthest from the tip any point of the cutter can stand while
    /// it is within `near` of the part's cylinder (the only points that a
    /// step of at most `near` can carry into the part), over the move
    /// `a..b`: the poses turn by `turn` about the rotary axis, so such a
    /// point moves at most this far per radian more than the tip. Across
    /// the cutter it reaches its widest body; along the pose, from its
    /// bottom up to where the pose leaves that cylinder - past the axis's
    /// distance along the pose, which is least at a move's lowest tip
    /// turned the whole turn.
    fn lever(&self, (ta, pa): (Point3, Point3), (tb, pb): (Point3, Point3), turn: f64, near: f64) -> f64 {
        let wide = if self.cut.shank_radius.is_finite() { self.cut.radius.max(self.cut.shank_radius) } else { self.cut.radius };
        let low = |t: Point3, pose: Point3| {
            let w = perp(self.ax, t);
            let along = w.dot(pose);
            let rest = (w.dot(w) - along * along).max(0.0).sqrt();
            along.min(along * turn.cos()) - rest
        };
        let high = (self.rho + near - low(ta, pa).min(low(tb, pb))).max(0.0);
        (wide * wide + high * high).sqrt()
    }

    /// Refuses the rapid `start..to` (its pose turning from the one held
    /// to `pose`) unless it is proved clear of the part: along one radial
    /// between two clear ends, or the real cutter at each sample grown by
    /// the step to the next.
    fn clear_rapid(&self, i: usize, start: &Pt, (to, pose): (Point3, Point3)) -> Result<(), GenError> {
        // Along one radial, between two clear ends: every height over a
        // seat is clear (a lift off the part, an approach to it).
        let d = to - start.tip;
        let on_ray = dist(start.pose, pose) <= RADIAL && dist(d, Point3::new(pose.x * d.dot(pose), pose.y * d.dot(pose), pose.z * d.dot(pose))) <= 1e-9;
        if on_ray && self.drop.clear_by(start.tip, pose, 0.0)? && self.drop.clear_by(to, pose, 0.0)? {
            return Ok(());
        }
        if self.march((start.tip, start.pose), (to, pose), self.depth)? {
            return Ok(());
        }
        Err(GenError::Invalid(format!(
            "{KIND} with {}: the rapid of move {i} would carry the cutter into the part between ({:.3}, {:.3}, {:.3}) and ({:.3}, {:.3}, {:.3})",
            self.cut.name(),
            start.tip.x,
            start.tip.y,
            start.tip.z,
            to.x,
            to.y,
            to.z
        )))
    }
}

#[cfg(test)]
#[path = "rotary_parallel_shaped_tests.rs"]
mod tests;
