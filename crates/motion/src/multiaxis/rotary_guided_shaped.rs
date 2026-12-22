//! Rotary Guided with a flat end mill or a bull nose (#7523, slice 3).
//!
//! The kind plans its passes as BALL CENTRES: the guides' twist, the
//! pass family spaced on the pushed-out ball centres, the swept-ball
//! proof ([`super::rotary_guided`]). It is run here with a ball of the
//! cutter's own radius and the real shank and holder, and every point
//! it states is then SEATED for the real cutter by slice 1's contact
//! model ([`super::rotary_parallel_shaped::Seat`], #8010): each stays on
//! the radial through its ball centre, with the same pose, and moves out
//! along it until the face, the rim or the corner rests on the mesh.
//! Every move between seated points is proved never to carry the real
//! cutter (and a shank wider than it) deeper than the seat's depth into
//! the part, split where it is not, cut as a step where the seat jumps,
//! or refused by name; every rapid is proved clear. A run of seated cuts
//! that stays on one straight line at one pose (across a flat, the A
//! held) is joined back into one chord: the pieces it is made of were
//! each proved, and together they sweep the same cutter over the same
//! line.
//!
//! What this slice does not prove for a flat or bull-nose tool is refused
//! by name before any planning ([`refuse`]).
//!
//! Provenance: drop-cutter seating along the tool axis from public CAM
//! literature; our own composition of this codebase's guided ball
//! kernel and slice 1's seat. No vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::tools::{Tool, ToolKind};

use super::axis::Axis;
use super::rotary_guided::{guided, RotaryGuidedParams};
use super::rotary_guided_extent::span;
use super::rotary_guided_link::RotaryGuidedLinks;
use super::rotary_parallel_shaped::{depth_of, Seat};
use super::rotary_shaped_drop::{ShapedCutter, ShapedDrop};
use super::rotary_shaped_geom::{dist, part_rho};
use super::tilt::AxisControl;

const KIND: &str = "Rotary Guided";
/// The words slice 1's seat names its kind with.
const SEAT_KIND: &str = "Rotary Parallel";
/// How far, mm, the point two joined chords meet at may stand off the
/// joined chord: far under the seat's graze margin.
const ON_LINE: f64 = 1e-9;

/// What the operation states besides the kernel's numbers: the stock to
/// leave, and whether "Do not touch" items or a radial stepdown are set.
#[derive(Clone, Copy, Debug, Default)]
pub struct GuidedShapedOptions {
    pub leave: f64,
    pub avoid: bool,
    pub stepdown: bool,
}

/// [`super::rotary_guided`] cut with the flat or bull-nose `cut` (the
/// params' tool is that cutter): the ball program, every point seated
/// for the real cutter. The options this slice does not prove are
/// refused by name first.
pub fn rotary_guided_shaped(
    guides: &[Vec<Point3>],
    (facets, ax): (&[Triangle], &Axis),
    p: &RotaryGuidedParams<'_>,
    c: &AxisControl,
    (cut, o): (&ShapedCutter, GuidedShapedOptions),
) -> Result<Toolpath, GenError> {
    if (cut.radius - p.tool.diameter * 0.5).abs() > 1e-9 {
        return Err(GenError::Invalid(format!("{KIND}: the cutter radius {} is not the planned tool's", cut.radius)));
    }
    refuse(cut, facets, ax, p, o)?;
    let budget = 0.25 * p.tolerance;
    if !(budget.is_finite() && budget > 0.0) {
        return Err(GenError::Invalid(format!("{KIND}: the chord budget {budget} is not a positive length")));
    }
    let ball_tool = ball_of(p.tool);
    let q = RotaryGuidedParams { tool: &ball_tool, ..*p };
    let ball = guided(guides, (facets, ax), &q, (c, None))?;
    let drop = ShapedDrop::new(facets, ax, cut)?;
    let seat = Seat { drop: &drop, ax, r: cut.radius, budget, cut, rho: part_rho(facets, ax), depth: depth_of(cut, p.tolerance).min(budget) };
    let mut out = seat.path(&ball).map_err(in_this_kind)?;
    out.moves = joined(out.moves);
    out.notes.push(format!(
        "{KIND}: cut with {} (diameter {:.3}, corner {:.3}) - each point of the ball passes is moved out along its \
         radial until the real cutter rests on the part; the rest it leaves is not measured yet, so the program cannot be posted",
        cut.name(),
        2.0 * cut.radius,
        cut.corner
    ));
    Ok(out)
}

/// The ball the passes are planned with: the cutter's diameter, flute,
/// shank and holder, rounded to a full ball at its tip.
fn ball_of(tool: &Tool) -> Tool {
    Tool { kind: ToolKind::BallNose, corner_r: tool.diameter * 0.5, ..tool.clone() }
}

/// A refusal of slice 1's seat in this kind's name.
fn in_this_kind(e: GenError) -> GenError {
    match e {
        GenError::Invalid(m) if m.starts_with(SEAT_KIND) => GenError::Invalid(format!("{KIND}{}", &m[SEAT_KIND.len()..])),
        e => e,
    }
}

pub(super) fn no(cut: &ShapedCutter, what: &str, fix: &str) -> GenError {
    GenError::Invalid(format!("{KIND} with {}: {what} is not proved for a flat or bull-nose tool yet - {fix}", cut.name()))
}

/// The options this slice refuses for a flat or bull-nose cutter, each
/// by name.
fn refuse(cut: &ShapedCutter, facets: &[Triangle], ax: &Axis, p: &RotaryGuidedParams<'_>, o: GuidedShapedOptions) -> Result<(), GenError> {
    if p.lateral_shift != 0.0 {
        return Err(no(cut, "a lateral shift (the cutter is seated on the radial through each ball centre)", "set the lateral shift to 0"));
    }
    if o.leave != 0.0 {
        return Err(no(cut, "a stock to leave (it plans a ball grown by the allowance)", "set it to 0 or use a ball-nose tool"));
    }
    if o.avoid {
        return Err(no(cut, "\"Do not touch\" items (their keep-out is built around a ball)", "clear them on this operation or use a ball-nose tool"));
    }
    if o.stepdown {
        return Err(no(cut, "a stepdown (its radial levels are laid and proved for a ball)", "leave the stepdown empty"));
    }
    if p.pass_lead != super::rotary_lead::RotaryLead::None {
        return Err(no(cut, "a pass lead (its arc is read for a ball, not seated)", "set the pass lead to none"));
    }
    if p.links != RotaryGuidedLinks::default() || p.angular_band.is_some() || p.radial_band.is_some() {
        return Err(no(cut, "a link style or a band (the operation offers neither)", "use the one-way passes over the whole part"));
    }
    // The held-end stop of the ball kernel: its passes stop at the end's
    // plane, where the flat's face would cut the held stock deeper.
    let r = cut.radius;
    if let (Some(stock), Some((m_lo, m_hi))) = (p.stock, span(ax, facets))
        && let Some((s_lo, s_hi)) = span(ax, stock)
    {
        let reach = 2.0 * r + p.tolerance;
        let (lo, hi) = p.window.map_or((m_lo, m_hi), |(a, b)| (m_lo.max(a), m_hi.min(b)));
        if (lo == m_lo && m_lo - s_lo > reach) || (hi == m_hi && s_hi - m_hi > reach) {
            return Err(no(cut, "stock that goes on past an end of the model (the held-end stop is built for a ball)", "use a ball-nose tool"));
        }
    }
    Ok(())
}

/// The seated moves with every run of cuts on one line at one pose
/// joined into one chord.
fn joined(moves: Vec<Move>) -> Vec<Move> {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    for m in moves {
        if let Some(l) = out.last_mut()
            && continues(l, &m)
        {
            l.to = m.to;
            continue;
        }
        out.push(m);
    }
    out
}

/// Whether the cut `m` goes on along the cut `l` at its pose: the same
/// kind, feed and pose, no arc, and `l`'s end on the chord from `l`'s
/// start to `m`'s end, between them.
fn continues(l: &Move, m: &Move) -> bool {
    if l.kind == MoveKind::Rapid || m.kind != l.kind || m.feed != l.feed || m.axis != l.axis || l.arc.is_some() || m.arc.is_some() || l.rotary.is_some() || m.rotary.is_some() {
        return false;
    }
    if dist(l.to, m.from) > 0.0 {
        return false;
    }
    let (d, e) = (m.to - l.from, l.to - l.from);
    let len2 = d.dot(d);
    if !(len2 > 0.0) {
        return false;
    }
    let u = e.dot(d) / len2;
    let foot = Point3::new(l.from.x + d.x * u, l.from.y + d.y * u, l.from.z + d.z * u);
    (0.0..=1.0).contains(&u) && dist(foot, l.to) <= ON_LINE && (m.to - l.to).dot(d) > 0.0
}

#[cfg(test)]
#[path = "rotary_guided_shaped_tests.rs"]
mod tests;
