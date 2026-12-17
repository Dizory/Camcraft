//! Implements the seed of the entry stage (#4895 step a2, design `docs/design/path-kernel-k0-rev3.md` 3.3): the entry point S, picked or computed as the centre of the largest inscribed circle (Preparata and Shamos, Computational Geometry, 1985, the largest empty circle; compass search as in Kolda, Lewis and Torczon, SIAM Review 45, 2003), and its check.
//!
//! - A pick is allowed (the refusal of #3327 changes) and checked. A pick
//!   that fails is refused by name. It is never moved to a better point.
//! - With no pick, S is the point of the clearing region with the largest
//!   room for the helix disc. The status line names it as the computed
//!   entry. The final rule of the computed S is its own issue (Q9,
//!   `docs/decisions/4895-controls-pick-the-seed.md`).
//! - The check, in this order: the helix with the tool on it keeps the full
//!   tool radius from each keep-out area ([`SEED_KEEP_OUT`]); S is inside
//!   the clearing region ([`SEED_OUTSIDE`]); the helix disc of radius r0
//!   about S is inside the clearing region ([`SEED_NO_ROOM`]).

use super::room::planar;
use super::EntryChoice;
use crate::region::{KernelRegion, PlanarRegion};
use crate::verdict::{Note, Refusal, Stage};
use crate::{KERNEL_TOL, Point2, Region};

/// Refusal reason: S is not inside the clearing region.
pub const SEED_OUTSIDE: &str = "the entry point is not inside the clearing region (the area of the tool centre on this level)";
/// Refusal reason: the helix disc about S does not fit in the clearing region.
pub const SEED_NO_ROOM: &str = "the helix disc about the entry point does not fit in the clearing region: a wall is nearer than the helix radius";
/// Refusal reason: the helix about S, with the tool on it, crosses a keep-out area.
pub const SEED_KEEP_OUT: &str = "the helix about the entry point, with the tool on it, comes nearer to a keep-out area than the tool radius";
/// Refusal reason: the clearing region is too large for the search of a computed S.
pub const SEED_TOO_LARGE: &str = "the clearing region has more edges than the search of the computed entry point takes";
/// Refusal reason: a pick with a coordinate that is not a finite number.
pub const BAD_PICK: &str = "a picked entry point needs finite coordinates";

/// The grid of start points of the search (each side).
pub const SEED_GRID: usize = 48;
/// The most edges of the clearing region and the keep-out that the search
/// of a computed S takes.
pub const MAX_SEED_EDGES: usize = 20_000;
/// The tolerance (mm) of the medial axis whose points start the search.
const MEDIAL_TOL: f64 = 0.01;
/// The most medial points that start the search.
const MAX_MEDIAL_STARTS: usize = 2_000;
/// The best start points that the compass search refines.
const REFINED: usize = 16;
/// The most steps of one compass search.
const MAX_STEPS: usize = 400;

/// The entry point S that passed the check.
#[derive(Clone, Debug, PartialEq)]
pub struct Seed {
    at: Point2,
    picked: bool,
    r0: f64,
    clearance: f64,
    note: Note,
}

impl Seed {
    /// The entry point: the pick itself, never moved, or the computed one.
    #[must_use]
    pub fn at(&self) -> Point2 {
        self.at
    }
    /// True when the user picked S.
    #[must_use]
    pub fn picked(&self) -> bool {
        self.picked
    }
    /// The radius r0 of the helix disc (the helix radius).
    #[must_use]
    pub fn helix_radius(&self) -> f64 {
        self.r0
    }
    /// The largest radius of a helix disc about S that the check passes:
    /// the distance to the nearest wall of the clearing region, or the gap
    /// to the keep-out less the tool radius, the smaller one.
    #[must_use]
    pub fn clearance(&self) -> f64 {
        self.clearance
    }
    /// The line for the status line: the picked or the computed entry.
    #[must_use]
    pub fn note(&self) -> &Note {
        &self.note
    }
}

/// A refused S: the named refusal (with the place found), the smallest
/// distance found and how far the point must move at least.
#[derive(Clone, Debug, PartialEq)]
pub struct SeedRefusal {
    refusal: Refusal,
    distance: Option<f64>,
    move_by: Option<f64>,
}

impl SeedRefusal {
    fn new(refusal: Refusal) -> Self {
        Self { refusal, distance: None, move_by: None }
    }
    fn found(refusal: Refusal, distance: f64, move_by: f64) -> Self {
        Self { refusal, distance: Some(distance), move_by: Some(move_by.max(0.0)) }
    }
    #[must_use]
    pub fn refusal(&self) -> &Refusal {
        &self.refusal
    }
    #[must_use]
    pub fn reason(&self) -> &'static str {
        self.refusal.reason()
    }
    /// The smallest distance found: from S to the nearest wall
    /// ([`SEED_NO_ROOM`], [`SEED_OUTSIDE`]) or to the keep-out ([`SEED_KEEP_OUT`]).
    #[must_use]
    pub fn smallest_distance(&self) -> Option<f64> {
        self.distance
    }
    /// How far S must move at least (mm) for the check to pass there.
    #[must_use]
    pub fn move_by(&self) -> Option<f64> {
        self.move_by
    }
    /// The fix text with its numbers, for the status line.
    #[must_use]
    pub fn text(&self) -> String {
        let place = self.refusal.place().map_or(String::new(), |p| format!(" at X{:.4} Y{:.4}", p.x, p.y));
        match (self.distance, self.move_by) {
            (Some(d), Some(m)) => format!("{}{place}: smallest distance {d:.4}; move the entry point at least {m:.4}", self.reason()),
            _ => format!("{}{place}", self.reason()),
        }
    }
}

impl From<SeedRefusal> for Refusal {
    fn from(s: SeedRefusal) -> Self {
        s.refusal
    }
}

/// The seed of the entry stage: the picked S of `choice` after its check,
/// or the computed S. r0 is the helix radius of the choice (default half
/// the tool radius, as the helix entry).
pub fn seed(r: &KernelRegion, choice: &EntryChoice) -> Result<Seed, SeedRefusal> {
    let p = planar(r).map_err(SeedRefusal::new)?;
    let r0 = choice.material().helix_radius().unwrap_or(0.5 * p.tool().radius());
    match choice.pick() {
        Some(at) => check(p, at, r0, true),
        None => check(p, computed(p, r0)?, r0, false),
    }
}

/// The check of S (3.3). The order names the cause that the user can fix:
/// the keep-out first (a pick inside it is outside the region too).
fn check(p: &PlanarRegion, at: Point2, r0: f64, picked: bool) -> Result<Seed, SeedRefusal> {
    let r = p.tool().radius();
    let (mut gap, near_keep) = nearest(p.keep_out(), at);
    if p.keep_out().contains(at) {
        gap = 0.0;
    }
    if gap < r0 + r {
        let why = Refusal::new(Stage::Entry, SEED_KEEP_OUT).at(near_keep.unwrap_or(at)).fix("move the entry point away from the keep-out area, or type a smaller helix diameter");
        return Err(SeedRefusal::found(why, gap, r0 + r - gap));
    }
    let (wall, near_wall) = nearest(p.center(), at);
    if !p.center().contains(at) {
        let why = Refusal::new(Stage::Entry, SEED_OUTSIDE).at(at).fix("pick the entry point inside the area of the tool centre, with room for the helix disc");
        return Err(SeedRefusal::found(why, wall, wall + r0));
    }
    if wall < r0 {
        let why = Refusal::new(Stage::Entry, SEED_NO_ROOM).at(near_wall.unwrap_or(at)).fix("move the entry point away from the wall, or type a smaller helix diameter");
        return Err(SeedRefusal::found(why, wall, r0 - wall));
    }
    let clearance = wall.min(gap - r);
    let text = if picked {
        format!("entry point picked at X{:.4} Y{:.4} (room {clearance:.4} for the helix radius {r0:.4})", at.x, at.y)
    } else {
        format!("entry point computed at X{:.4} Y{:.4}: the centre of the largest inscribed circle of the clearing region (room {clearance:.4} for the helix radius {r0:.4})", at.x, at.y)
    };
    let note = Note::new(Stage::Entry, text).map_err(SeedRefusal::new)?;
    Ok(Seed { at, picked, r0, clearance, note })
}

/// The distance from `at` to the edges of `area` and the nearest point of
/// them: infinite with no edge. A point inside the area is not 0 here: the
/// caller tests the inside.
fn nearest(area: &Region, at: Point2) -> (f64, Option<Point2>) {
    let mut best = (f64::INFINITY, None);
    for l in area.loops() {
        let pts = l.points();
        for (i, &a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            let q = foot(at, a, b);
            let d = (q.x - at.x).hypot(q.y - at.y);
            if d < best.0 {
                best = (d, Some(q));
            }
        }
    }
    best
}

/// The point of the segment `a`-`b` nearest to `p`.
fn foot(p: Point2, a: Point2, b: Point2) -> Point2 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    Point2::new(a.x + t * dx, a.y + t * dy)
}

/// The room of a helix disc about `at`: the distance to the nearest wall,
/// or the gap to the keep-out less the tool radius; `-inf` outside the
/// clearing region or inside a keep-out area.
fn room(p: &PlanarRegion, at: Point2) -> f64 {
    if !(at.x.is_finite() && at.y.is_finite()) || !p.center().contains(at) || p.keep_out().contains(at) {
        return f64::NEG_INFINITY;
    }
    let wall = nearest(p.center(), at).0;
    let keep = nearest(p.keep_out(), at).0 - p.tool().radius();
    wall.min(keep)
}

/// The computed S: the start points (the medial axis of the clearing region
/// and a grid over its box), the best ones refined by a compass search on
/// [`room`]; the largest room wins, the lowest X then Y on a tie.
fn computed(p: &PlanarRegion, r0: f64) -> Result<Point2, SeedRefusal> {
    let edges: usize = p.center().loops().iter().chain(p.keep_out().loops()).map(|l| l.points().len()).sum();
    if edges > MAX_SEED_EDGES {
        let why = Refusal::new(Stage::Entry, SEED_TOO_LARGE).fix("pick the entry point");
        return Err(SeedRefusal::new(why));
    }
    let no_room = || SeedRefusal::found(Refusal::new(Stage::Entry, SEED_NO_ROOM).fix("type a smaller helix diameter, or pre-drill a hole"), 0.0, r0);
    let Some((lo, hi)) = p.center().bounds() else { return Err(no_room()) };
    let span = (hi.x - lo.x).max(hi.y - lo.y);
    if !(span.is_finite() && span > KERNEL_TOL) {
        return Err(no_room());
    }
    let mut starts: Vec<Point2> = Vec::new();
    // The medial axis holds the centres of the largest circles of narrow
    // pieces that a grid can miss. A region that it refuses is still
    // searched on the grid; the check of S below is exact either way.
    if let Ok(axis) = p.center().medial_axis(MEDIAL_TOL, std::f64::consts::FRAC_PI_3) {
        let all: Vec<Point2> = axis.curves.iter().flat_map(|c| c.points.iter().copied()).collect();
        let every = all.len().div_ceil(MAX_MEDIAL_STARTS).max(1);
        starts.extend(all.into_iter().step_by(every));
    }
    let cell = span / SEED_GRID as f64;
    for i in 0..SEED_GRID {
        for j in 0..SEED_GRID {
            starts.push(Point2::new(lo.x + (i as f64 + 0.5) * cell, lo.y + (j as f64 + 0.5) * cell));
        }
    }
    let mut scored: Vec<(f64, Point2)> = starts.into_iter().map(|q| (room(p, q), q)).filter(|(v, _)| v.is_finite()).collect();
    if scored.is_empty() {
        return Err(no_room());
    }
    scored.sort_by(better);
    scored.truncate(REFINED);
    let mut best = scored.iter().map(|&(v, q)| refine(p, q, v, cell)).collect::<Vec<_>>();
    best.sort_by(better);
    best.first().map(|&(_, q)| q).ok_or_else(no_room)
}

/// The order of two scored points: the larger room first, then the lower
/// X, then the lower Y (a pure, total order).
fn better(a: &(f64, Point2), b: &(f64, Point2)) -> std::cmp::Ordering {
    b.0.total_cmp(&a.0).then(a.1.x.total_cmp(&b.1.x)).then(a.1.y.total_cmp(&b.1.y))
}

/// The compass search from `q` (room `v`) with the first step `step`: it
/// moves to the best of eight neighbours while that one has more room, and
/// halves the step when none has, down to the kernel tolerance.
fn refine(p: &PlanarRegion, mut q: Point2, mut v: f64, mut step: f64) -> (f64, Point2) {
    const H: f64 = std::f64::consts::FRAC_1_SQRT_2;
    const DIRS: [(f64, f64); 8] = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (H, H), (-H, H), (H, -H), (-H, -H)];
    for _ in 0..MAX_STEPS {
        if step < KERNEL_TOL {
            break;
        }
        let next = DIRS.iter().map(|d| Point2::new(q.x + step * d.0, q.y + step * d.1)).map(|n| (room(p, n), n)).min_by(better);
        match next {
            Some((nv, n)) if nv > v => (q, v) = (n, nv),
            _ => step *= 0.5,
        }
    }
    (v, q)
}
