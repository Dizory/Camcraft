//! #7091: the through-bore credit, on a hand-cut lattice. Provenance: our
//! own fixture - a 15 mm plate top round a 12-gon hole of radius 2.75 (a
//! coarse import's chords, sagitta 0.094 mm) and a Ø5.5 118 degree drill.

use super::*;
use crate::geometry::Point3;
use crate::stock_sim::deviate;

const R: f64 = 2.75;
const TOP: f64 = 15.0;
/// cot(59 deg): the 118 degree point.
const COT: f64 = 0.600_860_619_027_560_4;

fn ngon(r: f64, n: usize, push: Option<(usize, f64)>) -> Vec<(f64, f64)> {
    (0..n)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / n as f64;
            let rr = match push {
                Some((j, d)) if j == k => r + d,
                _ => r,
            };
            (rr * t.cos(), rr * t.sin())
        })
        .collect()
}

/// The plate's top: a ring of quads from the hole's polygon `h` out to a
/// 12-gon of radius 7 (columns beyond it read no part and are not judged).
fn top_ring(h: &[(f64, f64)]) -> Vec<Triangle> {
    let o = ngon(7.0, h.len(), None);
    let p = |q: (f64, f64)| Point3::new(q.0, q.1, TOP);
    let mut f = Vec::new();
    for k in 0..h.len() {
        let j = (k + 1) % h.len();
        f.push(Triangle::new(p(h[k]), p(o[k]), p(o[j])));
        f.push(Triangle::new(p(h[k]), p(o[j]), p(h[j])));
    }
    f
}

/// The lattice after a Ø5.5 drill at `(ax, 0)` from above the top to
/// Z -2.652 (1 mm break-through at the full diameter).
fn drilled(ax: f64) -> Dexel {
    let mut d = Dexel::block(-8.0, -8.0, 8.0, 8.0, TOP + 2.0, 0.05).expect("lattice");
    d.cut_cone(Point3::new(ax, 0.0, 20.0), Point3::new(ax, 0.0, -1.0 - R * COT), R, COT);
    d
}

fn bore(z_hi: f64) -> ThroughBore {
    ThroughBore { x: 0.0, y: 0.0, r: R, z_lo: 0.0, z_hi }
}

fn judged(ax: f64, h: &[(f64, f64)], b: ThroughBore) -> (usize, Deviation) {
    let dex = drilled(ax);
    let facets = top_ring(h);
    let mut dev = deviate(&dex, &facets, 0.01).expect("verdict");
    let before = dev.gouge_cells;
    credit_through_bores(&mut dev, &dex, &facets, &[b]);
    (before, dev)
}

#[test]
fn a_true_size_drill_on_the_axis_is_no_gouge_on_the_chords() {
    let (before, dev) = judged(0.0, &ngon(R, 12, None), bore(TOP));
    assert!(before > 0, "the fixture convicts the chord band without the credit");
    assert_eq!(dev.gouge_cells, 0, "{dev:?}");
    assert_eq!(dev.max_gouge, 0.0);
    assert!(dev.max_gouge_at.is_none());
    assert!(dev.gouge_volume.abs() < 1e-12);
}

#[test]
fn a_drill_off_the_axis_still_gouges_past_the_true_circle() {
    let (before, dev) = judged(0.3, &ngon(R, 12, None), bore(TOP));
    assert!(dev.gouge_cells > 0 && dev.gouge_cells < before, "{} of {before}", dev.gouge_cells);
    let at = dev.max_gouge_at.expect("located");
    assert!(at.x.hypot(at.y) >= R, "the worst cell stands outside the true circle: {at:?}");
}

#[test]
fn a_part_top_above_the_bore_entry_keeps_its_verdict() {
    // The bore's wall runs Z 0..14 under a top at 15: the wall is found
    // and round, but the part stands above its entry.
    let h = ngon(R, 12, None);
    let mut facets = top_ring(&h);
    let q = |p: (f64, f64), z: f64| Point3::new(p.0, p.1, z);
    for k in 0..h.len() {
        let j = (k + 1) % h.len();
        facets.push(Triangle::new(q(h[k], 0.0), q(h[j], 0.0), q(h[j], TOP - 1.0)));
    }
    let b = bore(TOP - 1.0);
    assert!(b.trusted_radius(&facets).is_some(), "the wall is trusted");
    let dex = drilled(0.0);
    let mut dev = deviate(&dex, &facets, 0.01).expect("verdict");
    let before = dev.gouge_cells;
    assert!(before > 0);
    assert_eq!(credit_through_bores(&mut dev, &dex, &facets, &[b]), 0);
    assert_eq!(dev.gouge_cells, before);
}

#[test]
fn a_wall_vertex_off_the_circle_shrinks_the_trusted_radius() {
    let h = ngon(R, 12, Some((3, 0.015)));
    let b = bore(TOP);
    let r = b.trusted_radius(&top_ring(&h)).expect("still round within the limit");
    assert!((r - (R - 0.015)).abs() < 1e-9, "{r}");
    let round = b.trusted_radius(&top_ring(&ngon(R, 12, None))).expect("round");
    assert!((round - R).abs() < 1e-9, "{round}");
}

#[test]
fn a_wall_off_the_circle_past_the_limit_or_missing_credits_nothing() {
    let h = ngon(R, 12, Some((3, BORE_FIT_LIMIT + 0.005)));
    assert_eq!(bore(TOP).trusted_radius(&top_ring(&h)), None);
    let (before, dev) = judged(0.0, &h, bore(TOP));
    assert_eq!(dev.gouge_cells, before, "an untrusted bore credits nothing");
    let far = ThroughBore { x: 3.0, ..bore(TOP) };
    assert_eq!(far.trusted_radius(&top_ring(&ngon(R, 12, None))), None, "no wall vertex on its circle");
}

#[test]
fn a_two_sided_count_leaves_no_count_without_a_column() {
    // A carried verdict counts a column once per side; the credit reads
    // the aggregates again from the columns it leaves.
    let dex = drilled(0.0);
    let facets = top_ring(&ngon(R, 12, None));
    let mut dev = deviate(&dex, &facets, 0.01).expect("verdict");
    dev.gouge_cells *= 2;
    dev.gouge_volume *= 2.0;
    assert!(credit_through_bores(&mut dev, &dex, &facets, &[bore(TOP)]) > 0);
    assert_eq!(dev.gouge_cells, 0, "{dev:?}");
    assert!(dev.gouge_volume.abs() < 1e-12 && dev.max_gouge_at.is_none());
}
