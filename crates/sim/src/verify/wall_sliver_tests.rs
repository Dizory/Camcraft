use super::wall_sliver::vertical_wall_sliver_mask;
use crate::geometry::{Point3, Triangle};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

#[test]
fn staggered_vertical_cylinder_chord_slivers_are_skipped() {
    // 10 stacked Z rings on a true vertical R = 10 mm cylinder, 72 angular
    // segments staggered by half a step each ring (sagitta ~ 0.0095 mm < 0.02 mm),
    // topped by a 45-degree chamfer ring to ensure a sharp bevel does not
    // prevent the vertical wall's chord slivers from being skipped.
    let (r, h, rings, segs) = (10.0, 10.0, 10usize, 72usize);
    let mut tris = Vec::new();
    let pt = |rad: f64, idx: f64, z: f64| {
        let th = std::f64::consts::TAU * idx / segs as f64;
        p(rad * th.cos(), rad * th.sin(), z)
    };
    for ring in 0..rings {
        let z0 = h * ring as f64 / rings as f64;
        let z1 = h * (ring + 1) as f64 / rings as f64;
        let base_off = if ring % 2 == 0 { 0.0 } else { 0.5 };
        for s in 0..segs {
            let i0 = s as f64 + base_off;
            let b0 = pt(r, i0, z0);
            let b1 = pt(r, i0 + 1.0, z0);
            let t0 = pt(r, i0 + 0.5, z1);
            let t1 = pt(r, i0 + 1.5, z1);
            tris.push(Triangle::new(b0, b1, t0));
            tris.push(Triangle::new(b1, t1, t0));
        }
    }
    let wall_count = tris.len();
    let top_off = if rings % 2 == 0 { 0.0 } else { 0.5 };
    for s in 0..segs {
        let i0 = s as f64 + top_off;
        let b0 = pt(r, i0, h);
        let b1 = pt(r, i0 + 1.0, h);
        let c0 = pt(r - 1.0, i0, h + 1.0);
        let c1 = pt(r - 1.0, i0 + 1.0, h + 1.0);
        tris.push(Triangle::new(b0, b1, c1));
        tris.push(Triangle::new(b0, c1, c0));
    }
    let mask = vertical_wall_sliver_mask(&tris);
    assert!(mask[..wall_count].iter().all(|&s| s), "every staggered vertical cylinder chord sliver must be skipped");
    assert!(mask[wall_count..].iter().all(|&s| !s), "45-deg top chamfer must stay kept");
}

#[test]
fn staggered_drafted_cone_overhang_is_kept() {
    // 200 staggered Z rings on a 5-deg drafted cone (R = 10 -> 11 mm over H = 11.43 mm,
    // per-ring dr = 0.005 mm < chord sagitta 0.0095 mm): net overhang is 1.0 mm, so
    // every facet must stay kept despite alternating local slopes.
    let (r0, r1, h, rings, segs) = (10.0, 11.0, 11.43, 200usize, 72usize);
    let mut tris = Vec::new();
    let pt = |rad: f64, idx: f64, z: f64| {
        let th = std::f64::consts::TAU * idx / segs as f64;
        p(rad * th.cos(), rad * th.sin(), z)
    };
    for ring in 0..rings {
        let f0 = ring as f64 / rings as f64;
        let f1 = (ring + 1) as f64 / rings as f64;
        let (ra, za) = (r0 + (r1 - r0) * f0, h * f0);
        let (rb, zb) = (r0 + (r1 - r0) * f1, h * f1);
        let base_off = if ring % 2 == 0 { 0.0 } else { 0.5 };
        for s in 0..segs {
            let i0 = s as f64 + base_off;
            let b0 = pt(ra, i0, za);
            let b1 = pt(ra, i0 + 1.0, za);
            let t0 = pt(rb, i0 + 0.5, zb);
            let t1 = pt(rb, i0 + 1.5, zb);
            tris.push(Triangle::new(b0, b1, t0));
            tris.push(Triangle::new(b1, t1, t0));
        }
    }
    let mask = vertical_wall_sliver_mask(&tris);
    assert!(mask.iter().all(|&s| !s), "every staggered drafted cone facet must be kept");
}

#[test]
fn narrow_leaning_tab_on_wide_nearly_vertical_wall_is_kept() {
    // A 1 mm-wide leaning tab (1.0 mm overhang in 60 strips) sharing every
    // strip edge along x = 1 with a 100 mm-wide nearly-vertical wall
    // (0.001 mm total tilt): Check 1 must keep the tab rather than letting
    // the wide wall dilute the component's weighted average slope.
    let (h, run, n) = (11.43, 1.0, 60usize);
    let mut tris = Vec::new();
    for i in 0..n {
        let (f0, f1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let (z0, z1) = (h * f0, h * f1);
        let (y0, y1) = (run * f0, run * f1);
        tris.push(Triangle::new(p(0.0, y0, z0), p(0.0, y1, z1), p(1.0, y1, z1)));
        tris.push(Triangle::new(p(0.0, y0, z0), p(1.0, y1, z1), p(1.0, y0, z0)));
        let (wy0, wy1) = (0.001 * f0, 0.001 * f1);
        tris.push(Triangle::new(p(1.0, y0, z0), p(1.0, y1, z1), p(101.0, wy1, z1)));
        tris.push(Triangle::new(p(1.0, y0, z0), p(101.0, wy1, z1), p(101.0, wy0, z0)));
    }
    let mask = vertical_wall_sliver_mask(&tris);
    for i in 0..n {
        assert!(!mask[4 * i] && !mask[4 * i + 1], "leaning tab strip {i} must be kept");
    }
}

#[test]
fn bowed_barrel_overhang_and_y_junction_fail_closed() {
    // Bowed wall: +0.5 mm overhang on z in [0, 5], -0.5 mm taper back on z in [5, 10],
    // split into 60 strips each half. Net endpoint delta is 0, but max R - min R = 0.5 mm.
    let (n, half_h, bulge) = (60usize, 5.0, 0.5);
    let mut tris = Vec::new();
    for i in 0..(2 * n) {
        let y_at = |k: usize| {
            if k <= n { bulge * (k as f64 / n as f64) } else { bulge * ((2 * n - k) as f64 / n as f64) }
        };
        let (z0, z1) = (half_h * i as f64 / n as f64, half_h * (i + 1) as f64 / n as f64);
        let (y0, y1) = (y_at(i), y_at(i + 1));
        tris.push(Triangle::new(p(0.0, y0, z0), p(0.0, y1, z1), p(10.0, y1, z1)));
        tris.push(Triangle::new(p(0.0, y0, z0), p(10.0, y1, z1), p(10.0, y0, z0)));
    }
    assert!(vertical_wall_sliver_mask(&tris).iter().all(|&s| !s), "bowed wall must be kept");

    // Three steep slivers meeting at one edge (coplanar Y-junction): unreadable -> fail closed.
    let e0 = p(0.0, 0.0, 0.0);
    let e1 = p(1.0, 0.0, 0.0);
    let y_junc = vec![
        Triangle::new(e0, e1, p(0.5, 0.004, 0.15)),
        Triangle::new(e0, e1, p(0.5, 0.005, 0.16)),
        Triangle::new(e0, e1, p(0.5, 0.003, 0.14)),
    ];
    assert!(vertical_wall_sliver_mask(&y_junc).iter().all(|&s| !s), "non-manifold Y-junction must fail closed");
}
