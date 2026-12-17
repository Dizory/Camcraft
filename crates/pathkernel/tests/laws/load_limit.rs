//! #4895 step a5, law `load_limit`: the load limit refusal of the load stage
//! (`docs/design/path-kernel-k0-rev3.md` 5, `docs/decisions/4895-load-limit-check.md`).
//! The material reading of each cutting move is the radial width of new
//! material; above `step x (1 + PLAN_TOL)` it is LOAD_OVER, with the place,
//! the reading and the step; a 180 deg cut is FULL_WIDTH_SLOT; the only
//! exempt places are the discs of one tool radius about the sharp convex
//! vertices of the clearing region (Q16), where the reading is a note. The
//! morphing spiral of control 1 is within the step on the material, and the
//! reading equals its radial step per turn. Each refusal is forced by name.
//!
//! The controls: tool D8 (R 4), leave 0.2, the helix D6 (r0 = 3), so the
//! helix and the flat circle leave a bore of radius 7 about S; the step 1.6.

use super::boundary_field::{STEP, TOL, control1, control2, field_of, p, pick, pocket, poly};
use camcraft_pathkernel::guide::spiral::{MorphSpiral, SpiralInput, spiral_guide};
use camcraft_pathkernel::load::{
    BAD_LIMIT_CUT, BAD_LIMIT_INPUT, FULL_WIDTH_SLOT, LIMIT_TOO_LONG, LOAD_NOT_PLANAR, LOAD_OVER, LOAD_PLACE_NOT_A_CORNER, LimitInput, LimitReading,
    LimitRefusal, PLAN_TOL, StockRead, load_limit,
};
use camcraft_pathkernel::{Chain, KernelRegion, Point2, Region, Selection, Stage, ToolShape, Verdict, WorkPlane, chain_region};
use std::f64::consts::FRAC_PI_2;

const R: f64 = 4.0;

/// A stock reader from a closure: material where it says so.
struct Stock<F: Fn(Point2) -> bool>(F);

impl<F: Fn(Point2) -> bool> StockRead for Stock<F> {
    fn material_at(&self, q: Point2) -> Option<bool> {
        Some((self.0)(q))
    }
}

/// The stock after the helix and the flat circle: material outside the bore.
fn bored(at: Point2) -> Stock<impl Fn(Point2) -> bool> {
    Stock(move |q: Point2| (q.x - at.x).hypot(q.y - at.y) > 3.0 + R)
}

fn spiral(r: &KernelRegion, at: Point2, round: f64, start: f64) -> (MorphSpiral, Vec<Point2>) {
    let f = field_of(r, &pick(r, at, 3.0), None, round, STEP);
    let v = spiral_guide(r, &f, &SpiralInput::new(STEP, start, TOL).unwrap()).unwrap();
    let corners = f.places().iter().map(|c| c.vertex()).collect();
    (v.out().unwrap().clone(), corners)
}

fn check(r: &KernelRegion, stock: &dyn StockRead, step: f64, corners: Vec<Point2>, cuts: &[Vec<Point2>]) -> Result<Verdict<LimitReading>, LimitRefusal> {
    load_limit(r, stock, &LimitInput::new(step, TOL).unwrap().with_corners(corners), cuts)
}

fn square() -> KernelRegion {
    pocket(poly(&[(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)]), vec![])
}

fn line(a: (f64, f64), b: (f64, f64)) -> Vec<Vec<Point2>> {
    vec![vec![p(a.0, a.1), p(b.0, b.1)]]
}

fn clean(e: &LimitRefusal) {
    let t = e.text();
    assert!(!t.contains("inf") && !t.contains("NaN"), "only finite numbers: {t}");
}

#[test]
fn load_limit_control_1_spiral_reads_its_radial_step_and_is_within_the_limit() {
    let r = control1();
    let (m, corners) = spiral(&r, p(0.0, 0.0), 0.0, 0.0);
    assert!(corners.is_empty(), "a round pocket has no load place");
    let v = check(&r, &bored(m.at()), STEP, corners, &[m.pts().to_vec()]).unwrap();
    assert!(v.postable(), "{v:?}");
    let Verdict::Done { out, notes, .. } = &v else { panic!("done") };
    assert!(notes.is_empty() && out.exempt.is_empty());
    // The reading is the radial step per turn, (20.8 - 3) / 12, within the
    // over-read bound of the reading (it reads high, never low).
    let s = (20.8 - 3.0) / 12.0;
    assert!(out.resolution < STEP * PLAN_TOL, "resolution {}", out.resolution);
    assert!((out.worst - s).abs() <= out.resolution, "worst {} at {:?}, step per turn {s}", out.worst, out.worst_at);
    assert!(out.worst <= STEP * (1.0 + PLAN_TOL));
}

#[test]
fn load_limit_control_1_spiral_above_a_smaller_step_is_load_over() {
    let r = control1();
    let (m, _) = spiral(&r, p(0.0, 0.0), 0.0, 0.0);
    let e = check(&r, &bored(m.at()), 1.3, vec![], &[m.pts().to_vec()]).unwrap_err();
    assert_eq!((e.refusal().stage(), e.reason()), (Stage::Load, LOAD_OVER));
    let (w, at) = (e.reading().unwrap(), e.refusal().place().unwrap());
    assert!(w > 1.3 * (1.0 + PLAN_TOL) && w <= (20.8 - 3.0) / 12.0 + 0.02, "reading {w}");
    assert_eq!(e.step(), Some(1.3));
    assert!(at.x.hypot(at.y) <= 20.8 + TOL, "the place is on the spiral: {at:?}");
    clean(&e);
}

#[test]
fn load_limit_control_2_spiral_is_within_the_limit_outside_its_corner_places() {
    let r = control2();
    let at = p(0.0, 28.0);
    let (m, corners) = spiral(&r, at, 2.0, FRAC_PI_2);
    assert_eq!(corners.len(), 6, "the six T corners");
    let v = check(&r, &bored(at), STEP, corners.clone(), &[m.pts().to_vec()]).unwrap();
    let Verdict::Done { out, notes, .. } = &v else { panic!("done: {v:?}") };
    assert!(out.worst <= STEP * (1.0 + PLAN_TOL), "worst {} at {:?}", out.worst, out.worst_at);
    assert_eq!(notes.len(), out.exempt.len(), "each exempt reading is a note");
    for e in &out.exempt {
        assert!(corners.contains(&e.corner) && (e.at.x - e.corner.x).hypot(e.at.y - e.corner.y) <= R + TOL, "{e:?}");
    }
}

#[test]
fn load_limit_a_side_cut_reads_its_width_and_above_the_step_is_refused_at_its_place() {
    let r = square();
    let band = |ae: f64| Stock(move |q: Point2| q.y > R - ae);
    let v = check(&r, &band(1.2), STEP, vec![], &line((-20.0, 0.0), (20.0, 0.0))).unwrap();
    let out = v.out().unwrap();
    assert!((out.worst - 1.2).abs() <= out.resolution, "worst {}", out.worst);
    // A band edge between two stock samples reads high, never low.
    let v = check(&r, &band(1.21), STEP, vec![], &line((-20.0, 0.0), (20.0, 0.0))).unwrap();
    let w = v.out().unwrap().worst;
    assert!(w >= 1.21 && w <= 1.21 + out.resolution, "worst {w}");
    let e = check(&r, &band(2.0), STEP, vec![], &line((-20.0, 0.0), (20.0, 0.0))).unwrap_err();
    assert_eq!((e.reason(), e.refusal().place()), (LOAD_OVER, Some(p(-20.0, 0.0))));
    assert!((e.reading().unwrap() - 2.0).abs() <= out.resolution && e.step() == Some(STEP));
    clean(&e);
}

#[test]
fn load_limit_a_full_width_cut_is_a_slot_also_in_a_load_place() {
    let r = square();
    let solid = Stock(|_: Point2| true);
    let e = check(&r, &solid, STEP, vec![], &line((-10.0, 0.0), (10.0, 0.0))).unwrap_err();
    assert_eq!((e.refusal().stage(), e.reason(), e.refusal().place()), (Stage::Load, FULL_WIDTH_SLOT, Some(p(-10.0, 0.0))));
    assert!((e.reading().unwrap() - 2.0 * R).abs() <= 1e-6);
    let c = vec![p(35.8, 35.8)];
    let e = check(&r, &solid, STEP, c, &line((33.0, 33.0), (35.8, 33.0))).unwrap_err();
    assert_eq!(e.reason(), FULL_WIDTH_SLOT, "the load place exempts the reading, not a slot");
}

#[test]
fn load_limit_a_reading_above_the_step_in_a_load_place_is_a_note_with_its_place() {
    let r = square();
    let band = Stock(|q: Point2| q.y > 35.0);
    let v = check(&r, &band, STEP, vec![p(35.8, 35.8)], &line((33.0, 33.0), (35.8, 33.0))).unwrap();
    let Verdict::Done { out, notes, .. } = &v else { panic!("done: {v:?}") };
    assert_eq!((out.exempt.len(), notes.len()), (1, 1));
    let e = out.exempt[0];
    assert!((e.reading - 2.0).abs() <= out.resolution && e.corner == p(35.8, 35.8), "{e:?}");
    assert!(notes[0].stage() == Stage::Load && notes[0].text().contains("X35.8000 Y35.8000"), "{}", notes[0].text());
    // The same cut with no named corner, and the same cut farther than one
    // tool radius from the corner: refused.
    let none = check(&r, &band, STEP, vec![], &line((33.0, 33.0), (35.8, 33.0))).unwrap_err();
    assert_eq!((none.reason(), none.refusal().place()), (LOAD_OVER, Some(p(33.0, 33.0))));
    let far = check(&r, &band, STEP, vec![p(35.8, 35.8)], &line((30.0, 33.0), (35.8, 33.0))).unwrap_err();
    assert_eq!((far.reason(), far.refusal().place()), (LOAD_OVER, Some(p(30.0, 33.0))));
}

/// A vertex of the clearing region where it turns right (a concave join).
fn reflex(r: &KernelRegion) -> Point2 {
    let c = r.planar().unwrap().center();
    for l in c.loops() {
        let pts = l.points();
        let n = pts.len();
        for k in 0..n {
            let (a, v, b) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
            if (v.x - a.x) * (b.y - v.y) - (v.y - a.y) * (b.x - v.x) < 0.0 {
                return v;
            }
        }
    }
    panic!("the T has concave joins")
}

#[test]
fn load_limit_refuses_by_name() {
    for (i, (step, tol)) in [(0.0, TOL), (-1.0, TOL), (f64::NAN, TOL), (f64::INFINITY, TOL), (STEP, 0.0), (STEP, f64::NAN)].into_iter().enumerate() {
        let e = LimitInput::new(step, tol).unwrap_err();
        assert_eq!((e.stage(), e.reason()), (Stage::Recipe, BAD_LIMIT_INPUT), "bad input {i}");
    }
    let r = square();
    let air = Stock(|_: Point2| false);
    let cut = line((-10.0, 0.0), (10.0, 0.0));
    // The step is at most the tool diameter.
    assert!(check(&r, &air, 2.0 * R, vec![], &cut).is_ok());
    let e = check(&r, &air, 2.0 * R + 0.01, vec![], &cut).unwrap_err();
    assert_eq!((e.refusal().stage(), e.reason()), (Stage::Recipe, BAD_LIMIT_INPUT));
    // A load place only at a convex vertex of the clearing region.
    assert!(check(&r, &air, STEP, vec![p(35.8, 35.8)], &cut).is_ok());
    let e = check(&r, &air, STEP, vec![p(0.0, 0.0)], &cut).unwrap_err();
    assert_eq!((e.reason(), e.refusal().place()), (LOAD_PLACE_NOT_A_CORNER, Some(p(0.0, 0.0))));
    let t = control2();
    let v = reflex(&t);
    assert_eq!(check(&t, &air, STEP, vec![v], &cut).unwrap_err().reason(), LOAD_PLACE_NOT_A_CORNER, "a concave join at {v:?}");
    let e = check(&r, &air, STEP, vec![p(f64::NAN, 0.0)], &cut).unwrap_err();
    assert_eq!((e.reason(), e.refusal().place()), (LOAD_PLACE_NOT_A_CORNER, None));
    clean(&e);
    // Cut points: finite and at most 1e12 in size.
    let e = check(&r, &air, STEP, vec![], &[vec![p(0.0, 0.0), p(f64::INFINITY, 0.0)]]).unwrap_err();
    assert_eq!((e.reason(), e.refusal().place()), (BAD_LIMIT_CUT, None));
    clean(&e);
    let e = check(&r, &air, STEP, vec![], &line((0.0, 0.0), (1e12 + 1e6, 0.0))).unwrap_err();
    assert_eq!(e.reason(), BAD_LIMIT_CUT);
    clean(&e);
    // The work bound: counted before any read.
    let e = check(&r, &air, STEP, vec![], &line((-1e11, 0.0), (1e11, 0.0))).unwrap_err();
    assert_eq!((e.refusal().stage(), e.reason()), (Stage::Load, LIMIT_TOO_LONG));
    // A region that is not planar.
    let chains = chain_region(
        &Selection::new(vec![Chain::open(vec![p(0.0, 0.0), p(10.0, 0.0)]).unwrap()]).unwrap(),
        WorkPlane::setup_xy(0.0).unwrap(),
        ToolShape::disc(1.0, 0.0, true, 10.0).unwrap(),
        Region::empty(),
    )
    .unwrap();
    assert_eq!(check(&chains, &air, STEP, vec![], &cut).unwrap_err().reason(), LOAD_NOT_PLANAR);
}

#[test]
fn load_limit_is_pure() {
    let r = square();
    let band = Stock(|q: Point2| q.y > 2.8);
    let cut = line((-20.0, 0.0), (20.0, 0.0));
    assert_eq!(check(&r, &band, STEP, vec![], &cut), check(&r, &band, STEP, vec![], &cut));
}
