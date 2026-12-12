//! The cover law of the 3D Finish boundary pass (#5591): the pass covers
//! the edge of the region that the raster lines cut, or the operation is
//! refused by name.
//!
//! - **The edge** is where the lines end, and the whole of the first and
//!   of the last line. An end of a line is its outermost piece end: a
//!   break inside a line (a step, a boss) is not an edge of the region.
//! - **Covered** means that a cut of the pass comes within one stepover
//!   (plus the finish tolerance) of the point. A line that starts farther
//!   from the pass meets more than its stepover there, which is the load
//!   that the pass exists to take away. The links between two pieces of
//!   the pass are not cuts.
//! - **After a clip.** The caller may clip the path to an area (area
//!   controls, picked faces, 'Do not touch'). [`BoundaryPlan`] keeps the
//!   pass and the lines in XY, so that the same law is asked again of what
//!   the clip leaves ([`BoundaryPlan::uncovered_within`]). There each end
//!   that the clip makes is an edge of the region too.
//!
//! Provenance: first principles - point to segment distance in the plane;
//! the law is this project's own answer to the review of #6683. No vendor
//! material consulted.

use crate::geo2d::Point2;

type Seg = (Point2, Point2);
type Poly = Vec<Point2>;

/// The boundary pass and the raster lines of one operation, in XY: the
/// pass's pieces, and the pieces of each line.
#[derive(Clone, Debug)]
pub struct BoundaryPlan {
    dir: (f64, f64),
    pass: Vec<Poly>,
    lines: Vec<Vec<Poly>>,
    step: f64,
    tol: f64,
}

impl BoundaryPlan {
    /// The plan of a raster along the unit direction `dir`, with the
    /// stepover `step` and the finish tolerance `tol`.
    pub(super) fn of<T>(dir: (f64, f64), pass: &[Vec<(Point2, T)>], lines: &[Vec<Vec<(Point2, T)>>], step: f64, tol: f64) -> Self {
        let xy = |run: &Vec<(Point2, T)>| run.iter().map(|s| s.0).collect::<Poly>();
        Self { dir, pass: pass.iter().map(xy).collect(), lines: lines.iter().map(|l| l.iter().map(xy).collect()).collect(), step, tol }
    }

    /// Why the pass does not cover the edge of the region that the lines
    /// cut, by name, or `None` when it does.
    pub(super) fn uncovered(&self) -> Option<String> {
        self.judge(&cut_segments(&self.pass), &self.lines, &[], false)
    }

    /// The same question after a clip. `keep` returns the pieces of the
    /// straight cut `a`-`b` that the clip leaves, in order, a piece that
    /// reaches `a` or `b` with that very point. The pass and the lines
    /// are cut by `keep`; each end that the clip makes on a line counts
    /// as an edge of the region. `None` when what is left of the pass
    /// covers what is left of the lines.
    pub fn uncovered_within(&self, keep: &dyn Fn(Point2, Point2) -> Vec<Seg>) -> Option<String> {
        let segs: Vec<Seg> =
            self.pass.iter().flat_map(|run| run.windows(2)).flat_map(|w| keep(w[0], w[1])).collect();
        let mut made: Vec<Point2> = Vec::new();
        let mut lines: Vec<Vec<Poly>> = Vec::with_capacity(self.lines.len());
        for line in &self.lines {
            let mut pieces: Vec<Poly> = Vec::new();
            for piece in line {
                let from = pieces.len();
                for w in piece.windows(2) {
                    for (a, b) in keep(w[0], w[1]) {
                        match pieces[from..].last_mut() {
                            Some(last) if last.last().is_some_and(|q| same(*q, a)) => last.push(b),
                            _ => pieces.push(vec![a, b]),
                        }
                    }
                }
                // An end that is not the piece's own end is one the clip made.
                let (first, last) = (piece.first(), piece.last());
                for kept in &pieces[from..] {
                    made.extend(kept.first().filter(|q| first.is_none_or(|f| !same(**q, *f))));
                    made.extend(kept.last().filter(|q| last.is_none_or(|l| !same(**q, *l))));
                }
            }
            lines.push(pieces);
        }
        self.judge(&segs, &lines, &made, true)
    }

    /// The `(u, v)` coordinates of `q`: `u` along the lines, `v` across.
    fn uv(&self, q: Point2) -> (f64, f64) {
        let (ux, uy) = self.dir;
        (q.x * ux + q.y * uy, q.y * ux - q.x * uy)
    }

    /// The law: each point of the edge of `lines`, and each point of
    /// `made`, within one stepover of a cut in `segs`.
    fn judge(&self, segs: &[Seg], lines: &[Vec<Poly>], made: &[Point2], clipped: bool) -> Option<String> {
        if segs.is_empty() {
            return Some(if clipped {
                "the 3D Finish boundary pass is cut away whole by the Boundary settings, the picked faces or a 'Do not \
                 touch' item - relax them, or turn the boundary pass off"
                    .into()
            } else {
                "the 3D Finish boundary pass found no ground to cut on the rectangle around the raster lines - turn \
                 the boundary pass off"
                    .into()
            });
        }
        // The first and the last line: the lowest and the highest in `v`.
        let outer = extremes(
            lines.iter().enumerate().filter_map(|(i, l)| l.iter().flatten().next().map(|&q| (self.uv(q).1, i))),
        );
        let mut worst: Option<(f64, Point2)> = None;
        let mut see = |q: Point2| {
            let d = segs.iter().map(|&s| seg_dist(q, s)).fold(f64::INFINITY, f64::min);
            // `d > w` is false for a distance that is not a number, so
            // that one is taken as the worst by its own arm.
            if d.is_nan() || worst.is_none_or(|(w, _)| d > w) {
                worst = Some((d, q));
            }
        };
        for (i, line) in lines.iter().enumerate() {
            if outer.contains(&Some(i)) {
                line.iter().flatten().for_each(|&q| see(q));
                continue;
            }
            // The two ends of the line: its piece ends lowest and highest in `u`.
            let ends = line.iter().flat_map(|run| [run.first(), run.last()]).flatten().map(|&q| (self.uv(q).0, q));
            extremes(ends).into_iter().flatten().for_each(&mut see);
        }
        made.iter().for_each(|&q| see(q));
        let limit = self.step + self.tol.max(1e-6);
        let (d, q) = worst?;
        let step = self.step;
        (d.is_nan() || d > limit).then(|| {
            let (what, cause, fix) = if clipped {
                (
                    " that the Boundary settings, the picked faces or a 'Do not touch' item leave",
                    "the pass does not follow the edge that they make",
                    "relax them",
                )
            } else {
                (
                    "",
                    "the pass follows the rectangle around the raster lines, so the region needs straight sides along \
                     and across the raster direction",
                    "turn the direction to the sides of the region",
                )
            };
            format!(
                "the 3D Finish boundary pass does not cover the edge of the cut region{what}: the raster reaches \
                 ({:.3}, {:.3}), {d:.3} mm from the pass, more than one stepover ({step:.3} mm) - {cause}; {fix}, or \
                 turn the boundary pass off",
                q.x, q.y
            )
        })
    }
}

/// The same XY point, to the bit (the clip hands a kept end back as it got it).
fn same(a: Point2, b: Point2) -> bool {
    a.x == b.x && a.y == b.y
}

/// The XY distance from `q` to the segment `a`-`b`.
fn seg_dist(q: Point2, (a, b): Seg) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - (a.x + dx * t)).hypot(q.y - (a.y + dy * t))
}

/// The pass's cuts as XY segments, with the samples of one straight
/// stretch merged (a side is one line in XY, however finely marched).
/// The moves between two runs are links, not cuts, and are not here.
fn cut_segments(pass: &[Poly]) -> Vec<Seg> {
    let mut segs: Vec<Seg> = Vec::new();
    for run in pass {
        let mut pts = run.iter().copied();
        let Some(mut a) = pts.next() else { continue };
        let mut b = a;
        for q in pts {
            // `q` extends the stretch when it lies on its line, beyond `b`.
            let (dx, dy, ex, ey) = (b.x - a.x, b.y - a.y, q.x - b.x, q.y - b.y);
            let straight = (dx * ey - dy * ex).abs() <= 1e-9 * (dx.hypot(dy) * ex.hypot(ey)).max(1e-12);
            if !(straight && dx * ex + dy * ey >= 0.0) {
                segs.push((a, b));
                a = b;
            }
            b = q;
        }
        segs.push((a, b));
    }
    segs
}

/// The lowest and the highest of `items` by their key, or `None` twice
/// for no item.
fn extremes<T: Copy>(items: impl Iterator<Item = (f64, T)>) -> [Option<T>; 2] {
    let mut lo: Option<(f64, T)> = None;
    let mut hi: Option<(f64, T)> = None;
    for (k, t) in items {
        if lo.is_none_or(|(m, _)| k < m) {
            lo = Some((k, t));
        }
        if hi.is_none_or(|(m, _)| k > m) {
            hi = Some((k, t));
        }
    }
    [lo.map(|e| e.1), hi.map(|e| e.1)]
}
