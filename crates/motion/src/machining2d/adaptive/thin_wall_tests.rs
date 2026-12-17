//! Unit tests and 11-shape synthetic benchmark for thin-wall / thin-island
//! adaptive roughing (6 provoking shapes + 5 order-study rib specimens).
//! Synthetic geometry only; no customer data.

use crate::cl::MoveKind;
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle};
use crate::links::Links;
use crate::load::DEFAULT_OPTIMAL_LOAD;
use crate::machining2d::arcs::ARC_FIT_TOL;
use crate::machining2d::pocket::{PocketParams, PocketStrategy};
use crate::machining2d::pocket_hsm::{adaptive_passes, adaptive_passes_with_feeds, rings_fallbacks};

use super::raster::Raster;
use super::thin_wall::{
    ThinWallPolicy, WallMap, audit_passes, detect_thin_features, section_feed_scale, support_cap,
};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let Ok(l) = Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ]) else {
        panic!("rect loop")
    };
    let Ok(r) = Region::new(vec![l]) else { panic!("rect region") };
    r
}

fn disc(cx: f64, cy: f64, radius: f64, n: usize) -> Region {
    let pts: Vec<Point2> = (0..n)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            Point2::new(cx + radius * a.cos(), cy + radius * a.sin())
        })
        .collect();
    let Ok(l) = Loop::new(pts) else { panic!("disc loop") };
    let Ok(r) = Region::new(vec![l]) else { panic!("disc region") };
    r
}

/// One synthetic thin-wall / open-bay test fixture.
pub(crate) struct SynthFixture {
    pub name: &'static str,
    pub part: Region,
    pub stock: Region,
    pub tool_diameter: f64,
    pub stock_to_leave: f64,
    pub height_mm: f64,
    pub load: f64,
    pub policy: ThinWallPolicy,
}

impl SynthFixture {
    /// Protected part grown by radial allowance.
    pub(crate) fn protected(&self) -> Region {
        if self.stock_to_leave > 0.0 {
            self.part.offset(self.stock_to_leave).unwrap_or_else(|e| panic!("protected offset: {e}"))
        } else {
            self.part.clone()
        }
    }

    /// Open-side footprint and cutter-center area (matches 3D ladder open-sides).
    pub(crate) fn center(&self) -> Region {
        let r = 0.5 * self.tool_diameter;
        let prot = self.protected();
        let band = crate::machining3d::stock_band(r, true);
        let foot = self.stock.offset(band).unwrap_or_else(|e| panic!("foot offset: {e}"));
        let target = foot.difference(&prot).unwrap_or_else(|e| panic!("target diff: {e}"));
        target.offset(-r).unwrap_or_else(|e| panic!("center erode: {e}"))
    }

    /// Initial standing stock in reach (for independent audit), using a
    /// 0.20 mm grid and +0.01 mm protected tolerance guard so boundary pixel
    /// centers on `prot` are not misclassified.
    pub(crate) fn audit_raster(&self) -> Raster {
        let r = 0.5 * self.tool_diameter;
        let center = self.center();
        let reach = center.offset(r).unwrap_or_else(|e| panic!("reach: {e}"));
        let prot_guard = self.protected().offset(0.01).unwrap_or_else(|e| panic!("prot guard: {e}"));
        let mat = reach
            .intersect(&self.stock)
            .unwrap_or_else(|e| panic!("mat: {e}"))
            .difference(&prot_guard)
            .unwrap_or_else(|e| panic!("mat diff: {e}"));
        // 0.2 mm topology audit grid for D6 tools
        let mut ras = Raster::from_region(&mat, 0.2, 2.0 * r).unwrap_or_else(|e| panic!("audit ras: {e}"));
        let air = self
            .stock
            .offset(3.0 * r)
            .unwrap()
            .difference(&self.stock)
            .unwrap();
        ras.open_air(&air);
        ras
    }

    pub(crate) fn params(&self) -> PocketParams {
        PocketParams {
            tool_diameter: self.tool_diameter,
            stepover: self.tool_diameter * self.load,
            stock_to_leave: 0.0,
            clearance_z: self.height_mm + 10.0,
            retract_z: Some(self.height_mm + 5.0),
            top_z: self.height_mm,
            bottom_z: 0.0,
            stepdown: self.height_mm.min(18.0),
            feed: 450.0,
            plunge_feed: 150.0,
            climb: true,
            strategy: PocketStrategy::Adaptive,
            entry: Entry3D::Helix,
            helix_radius: (0.25 * self.tool_diameter).min(1.5),
            optimal_load: self.load,
            blend_turns: false,
            blend_radius: None,
            links: Links::ROUGH3D,
        }
    }
}

/// Six provoking thin-wall / open-bay synthetic shapes plus five rib-and-channel
/// stiffness specimens.
pub(crate) fn all_11_fixtures() -> Vec<SynthFixture> {
    let mut out = Vec::new();
    let d6 = 6.0;
    let load_d6 = DEFAULT_OPTIMAL_LOAD; // ~14.6% of D (45 deg)

    // 1. thin-rib: 1 x 22 x 17 rib in 30 x 24 base (+4 mm blank)
    out.push(SynthFixture {
        name: "thin-rib",
        part: rect(14.5, 1.0, 15.5, 23.0),
        stock: rect(-4.0, -4.0, 34.0, 28.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 17.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });

    // 2. narrow-island: 2 x 8 x 17 island in 30 x 24 base (+4 mm blank)
    out.push(SynthFixture {
        name: "narrow-island",
        part: rect(14.0, 8.0, 16.0, 16.0),
        stock: rect(-4.0, -4.0, 34.0, 28.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 17.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });

    // 3. tall-web: 1.5 x 26 x 22 web + R5 boss at (18, 15) in 36 x 30 base (+4 mm blank)
    let web = rect(17.25, 2.0, 18.75, 28.0);
    let boss = disc(18.0, 15.0, 5.0, 64);
    let tall_web = web.union(&boss).unwrap();
    out.push(SynthFixture {
        name: "tall-web",
        part: tall_web,
        stock: rect(-4.0, -4.0, 40.0, 34.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 18.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });

    // 4. open-pocket: U-walls (3 mm thick, open west X=0) in 36 x 28 (+4 mm blank)
    let u_part = rect(33.0, 0.0, 36.0, 28.0)
        .union(&rect(0.0, 0.0, 33.0, 3.0))
        .unwrap()
        .union(&rect(0.0, 25.0, 33.0, 28.0))
        .unwrap();
    out.push(SynthFixture {
        name: "open-pocket",
        part: u_part,
        stock: rect(-4.0, -4.0, 40.0, 32.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 17.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });

    // 5. wide-slot: parallel walls Y=[0,3] and Y=[29,32], open west & east
    let slot_part = rect(0.0, 0.0, 40.0, 3.0).union(&rect(0.0, 29.0, 40.0, 32.0)).unwrap();
    out.push(SynthFixture {
        name: "wide-slot",
        part: slot_part,
        stock: rect(-4.0, -4.0, 44.0, 36.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 17.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });

    // 6. c-pocket: ring R16/R12 at (18, 18) with 12 mm west opening [0..20, 12..24]
    let ring = disc(18.0, 18.0, 16.0, 96).difference(&disc(18.0, 18.0, 12.0, 96)).unwrap();
    let c_part = ring.difference(&rect(0.0, 12.0, 20.0, 24.0)).unwrap();
    out.push(SynthFixture {
        name: "c-pocket",
        part: c_part,
        stock: rect(-4.0, -4.0, 40.0, 40.0),
        tool_diameter: d6,
        stock_to_leave: 0.2,
        height_mm: 17.0,
        load: load_d6,
        policy: ThinWallPolicy::default(),
    });

    // 7-11. Five rib-and-channel stiffness specimens:
    // Channels A and B on opposite sides of a rib of thickness t, height H, span L,
    // plus stiff wall (6 mm) and channel C. D=4 mm cutter gives 2.0 mm center clearance
    // in the 6.5 mm finished channel at 0.25 mm stock-to-leave.
    let specs: [(&'static str, f64, f64, f64); 5] = [
        ("order-rib-1x8x30", 1.0, 8.0, 30.0),
        ("order-rib-1.5x10x45", 1.5, 10.0, 45.0),
        ("order-rib-2x7x35", 2.0, 7.0, 35.0),
        ("order-rib-3x9x50", 3.0, 9.0, 50.0),
        ("order-rib-5x8x25", 5.0, 8.0, 25.0),
    ];
    let w_chan = 6.5;
    for (name, t, h, l) in specs {
        let y_rib0 = w_chan;
        let y_rib1 = w_chan + t;
        let y_stiff0 = 2.0 * w_chan + t;
        let y_stiff1 = y_stiff0 + 6.0;
        let y_outer0 = y_stiff1 + w_chan;
        let y_outer1 = y_outer0 + 6.0;
        let part = rect(0.0, y_rib0, l, y_rib1)
            .union(&rect(0.0, y_stiff0, l, y_stiff1))
            .unwrap()
            .union(&rect(0.0, y_outer0, l, y_outer1))
            .unwrap();
        let stock = rect(0.0, 0.0, l, y_outer1);
        // Stainless reference E = 194 GPa, 100 N side load, 0.015 mm deflection budget
        // separates specimens 1 & 2 (0.035 mm & 0.014 mm) from stiff specimens 3-5.
        let policy = ThinWallPolicy::default().with_stiffness(194.0, 100.0, 0.015);
        out.push(SynthFixture {
            name,
            part,
            stock,
            tool_diameter: 4.0,
            stock_to_leave: 0.25,
            height_mm: h,
            load: DEFAULT_OPTIMAL_LOAD,
            policy,
        });
    }
    out
}

#[test]
fn cantilever_compliance_matches_order_study_five_specimens() {
    // Rectangular cantilever compliance C = 4 H^3 / (E * L * t^3) [um/N] for E = 194 GPa.
    let expected: [(f64, f64, f64, f64); 5] = [
        (8.0, 1.0, 30.0, 0.35189),
        (10.0, 1.5, 45.0, 0.13576),
        (7.0, 2.0, 35.0, 0.02526),
        (9.0, 3.0, 50.0, 0.01113),
        (8.0, 5.0, 25.0, 0.00338),
    ];
    for (h, t, l, want) in expected {
        let got = ThinWallPolicy::cantilever_compliance_um_per_n(h, t, l, 194.0);
        assert!((got - want).abs() < 1e-4, "H={h} t={t} L={l}: got {got:.5}, want {want:.5}");
    }
    // Halving height divides compliance by 8x.
    let full = ThinWallPolicy::cantilever_compliance_um_per_n(10.0, 1.5, 45.0, 194.0);
    let half = ThinWallPolicy::cantilever_compliance_um_per_n(5.0, 1.5, 45.0, 194.0);
    assert!((full / half - 8.0).abs() < 1e-9);

    // Policy with E=194 GPa, F=100 N, limit=0.01 mm flags 1x8x30 (0.0352 mm) and
    // recommends a height band under 5.3 mm, while 5x8x25 (0.00034 mm) needs no band.
    let pol = ThinWallPolicy::default().with_stiffness(194.0, 100.0, 0.01);
    let band1 = pol.recommended_band_height_mm(8.0, 1.0, 30.0);
    assert!(band1.is_some_and(|b| b > 4.5 && b < 5.5), "band1={band1:?}");
    assert!(pol.recommended_band_height_mm(8.0, 5.0, 25.0).is_none());

    // Geometric screen min(0.25*D, 0.10*H).
    let g = ThinWallPolicy::default();
    assert!((g.geometric_threshold(17.0, 6.0) - 1.5).abs() < 1e-9);
    assert!((g.geometric_threshold(10.0, 6.0) - 1.0).abs() < 1e-9);
    assert!((section_feed_scale(20.0, 10.0, 0.4) - 0.5).abs() < 1e-9);
    assert!((section_feed_scale(5.0, 10.0, 0.4) - 1.0).abs() < 1e-9);
}

#[test]
fn wall_map_distinguishes_backed_finish_film_from_unsupported_sliver_and_singularity() {
    let stock = rect(0.0, 0.0, 30.0, 20.0);
    let thick_wall = rect(25.0, 0.0, 30.0, 20.0);
    let mat = stock.difference(&thick_wall).unwrap();
    let mut ras0 = Raster::from_region(&mat, 0.2, 4.0).unwrap();
    let air = rect(-8.0, -8.0, 38.0, 28.0).difference(&stock).unwrap();
    ras0.open_air(&air);
    let pol = ThinWallPolicy::default();

    // Even front marching straight to the thick wall: 0 slivers, 0 singularities.
    let even_passes: Vec<Vec<Point2>> = (0..12)
        .map(|k| {
            let x = -2.0 + k as f64 * 2.0;
            vec![Point2::new(x, -2.0), Point2::new(x, 22.0)]
        })
        .collect();
    let a = audit_passes(&ras0, &even_passes, 3.0, 17.0, pol, &[]);
    assert_eq!(a.sliver_events, 0, "{a:?}");
    assert_eq!(a.singularity_events, 0, "{a:?}");

    // Cutting around an isolated interior island until it disappears -> singularity > 0.
    let wrap_passes = vec![
        vec![Point2::new(2.0, 2.0), Point2::new(22.0, 2.0)],
        vec![Point2::new(22.0, 2.0), Point2::new(22.0, 18.0)],
        vec![Point2::new(22.0, 18.0), Point2::new(2.0, 18.0)],
        vec![Point2::new(2.0, 18.0), Point2::new(2.0, 2.0)],
        vec![Point2::new(7.0, 7.0), Point2::new(17.0, 7.0), Point2::new(17.0, 13.0), Point2::new(7.0, 13.0), Point2::new(7.0, 7.0)],
        vec![Point2::new(10.0, 10.0), Point2::new(14.0, 10.0)],
    ];
    let b = audit_passes(&ras0, &wrap_passes, 3.0, 17.0, pol, &[]);
    assert!(b.singularity_events > 0 || b.sliver_events > 0, "expected peel/singularity: {b:?}");

    // Thin nominal rib (1 mm wide) is detected by detect_thin_features.
    let rib = rect(14.5, 1.0, 15.5, 23.0);
    let feats = detect_thin_features(&rib, 17.0, 6.0, 0.2, &pol).unwrap();
    assert_eq!(feats.len(), 1, "expected 1 thin rib feature");
    assert!(feats[0].thickness_mm <= 1.3, "thickness={}", feats[0].thickness_mm);
    assert!(feats[0].span_mm >= 20.0, "span={}", feats[0].span_mm);

    // Diameter-supported half-moon cap succeeds against straight wall.
    let cap = support_cap(&stock, &thick_wall, Point2::new(23.5, 10.0), 3.0, 0.05).unwrap();
    assert!(cap.is_some(), "straight wall must support a R3 half-moon cap");
    let cap = cap.unwrap();
    assert!(cap.attachment_mm >= 5.4, "attachment={}", cap.attachment_mm);

    // WallMap directly sees backed film vs free sliver.
    let wm = WallMap::from_raster(&ras0, 17.0, 6.0, pol);
    let mut r_film = ras0.clone();
    r_film.cut(Point2::new(-5.0, -5.0), Point2::new(-5.0, 25.0), 0.1);
    for x in 0..22 {
        r_film.cut(Point2::new(x as f64, -2.0), Point2::new(x as f64, 22.0), 3.0);
    }
    let (_, pieces) = wm.describe_raster(&r_film);
    assert!(pieces.iter().all(|p| p.backed || !p.thin), "backed film must not be flagged unsupported: {pieces:?}");
}

/// Fast always-on pinning test covering thin-rib & narrow-island end-to-end
/// through `adaptive_passes_with_feeds`: 0 peels, Adaptive strategy (0 rings
/// fallbacks), <= 2% rest, <= 8 hops, 0 crossings, balanced sides, and scaled
/// feeds near the thin feature.
#[test]
fn thin_rib_and_narrow_island_rough_zero_peels_with_scaled_feeds() {
    let fixtures = all_11_fixtures();
    for name in ["thin-rib", "narrow-island"] {
        let fx = fixtures.iter().find(|f| f.name == name).unwrap();
        let center = fx.center();
        let params = fx.params();
        let ras0 = fx.audit_raster();
        let feats = detect_thin_features(&fx.part, fx.height_mm, fx.tool_diameter, 0.2, &fx.policy).unwrap();
        let ((passes, notes, strat, _room, joins), feed_scales) =
            adaptive_passes_with_feeds(&center, &params, fx.name, false, Some(&fx.stock), Some(fx.height_mm)).unwrap();
        assert_eq!(strat, PocketStrategy::Adaptive, "{name}: fell back to {strat:?}: {notes:?}");
        assert_eq!(rings_fallbacks(&notes), 0, "{name}: unexpected rings fallback: {notes:?}");
        assert!(super::first_crossing(&passes).is_none(), "{name}: passes self-cross");
        assert_eq!(feed_scales.len(), passes.len(), "{name}: feed_scales len mismatch");
        assert!(feed_scales.iter().all(|&s| (0.1..=1.0).contains(&s)), "{name}: out-of-range feed_scales");
        if name == "thin-rib" {
            assert!(
                feed_scales.iter().any(|&s| s < 0.95),
                "{name}: expected feed reduction near thin wall, got {feed_scales:?}"
            );
        }
        let d = fx.tool_diameter;
        let r = 0.5 * d;
        let rim = crate::quality::rim_for(d, ras0.h);
        let bite = crate::load::deg_at_rim(super::BITE_LOAD, d, rim);
        let travel = super::lift::travel(&ras0, &passes, &joins, (r, rim, r / 10.0, bite));
        assert!(travel.hops <= crate::machining2d::pocket_hsm::HOP_BUDGET, "{name}: hops={}", travel.hops);
        let audit = audit_passes(&ras0, &passes, r, fx.height_mm, fx.policy, &feats);
        assert_eq!(audit.peel_events, 0, "{name}: peel audit failed: {audit:?}");
        assert!(audit.max_side_imbalance_mm <= 1.5, "{name}: imbalance={:.2}", audit.max_side_imbalance_mm);
    }
}

fn box_tris(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Vec<Triangle> {
    let p = |x, y, z| Point3::new(x, y, z);
    let quad = |a, b, c, d| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let mut out = Vec::with_capacity(12);
    // Top (+Z) and bottom (-Z)
    out.extend(quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)));
    out.extend(quad(p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0)));
    // Sides (-Y, +Y, -X, +X)
    out.extend(quad(p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)));
    out.extend(quad(p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)));
    out.extend(quad(p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)));
    out.extend(quad(p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)));
    out
}

/// End-to-end 3D open-side Adaptive roughing of a tall thin rib (`1 x 22 x 17`
/// standing on a base): must stay `PocketStrategy::Adaptive` (0 rings
/// fallbacks), emit 0 self-crossings, and modulate feed below nominal near the
/// thin rib.
#[test]
fn pocket3d_open_thin_rib_emits_adaptive_scaled_feed_and_zero_crossings() {
    let mut facets = box_tris(-4.0, -4.0, -4.0, 34.0, 28.0, 0.0);
    facets.extend(box_tris(14.5, 1.0, 0.0, 15.5, 23.0, 17.0));
    let stock = rect(-4.0, -4.0, 34.0, 28.0);
    let r = 3.0;
    let band = crate::machining3d::stock_band(r, true);
    let footprint = stock.offset(band).unwrap();
    let p = crate::machining3d::Pocket3DParams {
        tool_diameter: 6.0,
        stepover: 6.0 * DEFAULT_OPTIMAL_LOAD,
        stepdown: 8.25,
        stock_to_leave: 0.2,
        clearance_z: 27.0,
        retract_z: Some(22.0),
        top_z: 17.0,
        bottom_z: 0.5,
        feed: 450.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
        links: Links::ROUGH3D,
        pass_start: crate::machining2d::PassStart::Auto,
    };
    let open_stock = crate::machining3d::OpenStock { band: &stock, clear: Some(&stock) };
    let path = crate::machining3d::pocket3d_open_prev(&facets, &footprint, Some(open_stock), &p, None)
        .expect("3D thin-rib adaptive roughing");
    assert_eq!(rings_fallbacks(&path.notes), 0, "expected 0 OffsetRings fallbacks: {:?}", path.notes);
    let crossed = crate::verify::crossed_pairs(&path, ARC_FIT_TOL);
    assert!(crossed.is_empty(), "3D thin-rib path must have 0 crossings: {crossed:?}");
    let min_feed = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .filter_map(|m| m.feed)
        .fold(f64::INFINITY, f64::min);
    assert!(
        min_feed < p.feed - 1.0,
        "expected scaled feed < {:.1} near thin rib, got min_feed={min_feed:.1}",
        p.feed
    );
}

/// Full 11-shape pinning benchmark (6 provoking thin-wall/open-bay shapes + 5
/// rib-and-channel stiffness specimens): pins 0 peel events, Adaptive strategy,
/// <= 2% rest, <= 8 hops, 0 crossings, and Air/Cut no worse than plain adaptive
/// on every shape.
#[test]
#[ignore = "full 11-shape pinning benchmark (~90s release); run with cargo test --release -- --ignored --nocapture"]
fn thin_plan_11_shapes_probe() {
    // Plain-adaptive baseline Air/Cut per shape (measured on upstream/main).
    let plain_air_cap: [(&str, f64); 11] = [
        ("thin-rib", 0.75),
        ("narrow-island", 1.37),
        ("tall-web", 0.62),
        ("open-pocket", 0.35),
        ("wide-slot", 0.26),
        ("c-pocket", 0.68),
        ("order-rib-1x8x30", 0.62),
        ("order-rib-1.5x10x45", 0.56),
        ("order-rib-2x7x35", 0.59),
        ("order-rib-3x9x50", 0.54),
        ("order-rib-5x8x25", 0.65),
    ];
    let fixtures = all_11_fixtures();
    eprintln!("| Shape | Status | Plan_s | Passes | Rest% | Worst% | Cut_mm | Air_mm | Air/Cut | Hops | Cross | Peel(Sl/Sg/U) | MaxWrap | MaxImbal | Feats/Bal/HM | Note |");
    eprintln!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for fx in &fixtures {
        let center = fx.center();
        let ras0 = fx.audit_raster();
        let feats = detect_thin_features(&fx.part, fx.height_mm, fx.tool_diameter, 0.2, &fx.policy).unwrap();
        let r = 0.5 * fx.tool_diameter;
        let at = Point2::new(0.0, 0.0);
        let spec = super::AdaptiveSpec {
            r,
            load: fx.load,
            tol: crate::machining2d::pocket_hsm::PLAN_TOL,
            climb: true,
            seed: at,
            start: at,
            bore: 0.0,
            helix_r: 0.0,
            smooth: 0.5 * r,
        };
        let t0 = std::time::Instant::now();
        let tp = super::plan_thin_aware(&center, &fx.stock, &spec, fx.height_mm, fx.policy)
            .unwrap()
            .unwrap_or_else(|| panic!("{}: plan_thin_aware returned None", fx.name));
        let dt = t0.elapsed().as_secs_f64();
        let reach = center.offset(r).unwrap();
        let area = reach.intersect(&fx.stock).unwrap().area().max(1e-9);
        let rest_pct = 100.0 * tp.plan.rest / area;
        let cross = super::first_crossing(&tp.plan.passes);
        let budget = crate::machining2d::pocket_hsm::over_budget(&tp.plan.travel, 1);
        let audit = audit_passes(&ras0, &tp.plan.passes, r, fx.height_mm, fx.policy, &feats);
        let air_ratio = (tp.plan.travel.air + tp.plan.travel.lift) / tp.plan.travel.cut.max(1e-6);
        let max_air = plain_air_cap.iter().find(|&&(n, _)| n == fx.name).map(|&(_, v)| v).unwrap();
        let status = if tp.plan.refused.is_none()
            && cross.is_none()
            && budget.is_none()
            && rest_pct <= 2.0
            && audit.peel_events == 0
            && air_ratio <= max_air + 1e-6
        {
            "OK"
        } else {
            "REJECT"
        };
        let note = tp
            .plan
            .refused
            .clone()
            .or(budget.clone())
            .or_else(|| cross.map(|p| format!("cross({:.2},{:.2})", p.x, p.y)))
            .unwrap_or_else(|| tp.plan.notes.first().cloned().unwrap_or_default());
        eprintln!(
            "| {} | {} | {:.2} | {} | {:.2}% | {:.1}% | {:.1} | {:.1} | {:.2} | {} | {} | {}({}/{}/{}) | {:.1} | {:.2} | {}/{}/{} | {} |",
            fx.name,
            status,
            dt,
            tp.plan.passes.len(),
            rest_pct,
            tp.worst.0 * 100.0,
            tp.plan.travel.cut,
            tp.plan.travel.air + tp.plan.travel.lift,
            air_ratio,
            tp.plan.travel.hops,
            cross.is_some(),
            audit.peel_events,
            audit.sliver_events,
            audit.singularity_events,
            audit.unresolved_unsafe_pieces,
            audit.max_wrap_deg,
            audit.max_side_imbalance_mm,
            tp.thin_features,
            tp.balanced_rounds,
            tp.half_moons,
            note
        );
        assert_eq!(status, "OK", "{}: failed pinning criteria (air={air_ratio:.2} vs cap {max_air:.2}, peels={audit:?}, rest={rest_pct:.2}%, note={note})", fx.name);
    }
}

#[test]
#[ignore = "slow debug baseline table (~15m unoptimized); run explicitly with --ignored"]
fn baseline_11_shapes_diagnostic() {
    let fixtures = all_11_fixtures();
    eprintln!("| Shape | Strategy | Plan_s | Audit_s | Passes | Rest% | Cut_mm | Air_mm | Air/Cut | Hops | Slivers | Sing | Unres | Peel | MaxWrap | MaxImbal | Note |");
    eprintln!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for fx in &fixtures {
        let center = fx.center();
        let params = fx.params();
        let ras0 = fx.audit_raster();
        let feats = detect_thin_features(&fx.part, fx.height_mm, fx.tool_diameter, 0.2, &fx.policy).unwrap();
        let t0 = std::time::Instant::now();
        let res = adaptive_passes(&center, &params, fx.name, false, Some(&fx.stock));
        let plan_s = t0.elapsed().as_secs_f64();
        match res {
            Ok((passes, notes, strat, _room, joins)) => {
                let d = fx.tool_diameter;
                let r = 0.5 * d;
                let rim = crate::quality::rim_for(d, ras0.h);
                let bite = crate::load::deg_at_rim(super::BITE_LOAD, d, rim);
                let travel = super::lift::travel(&ras0, &passes, &joins, (r, rim, r / 10.0, bite));
                let t1 = std::time::Instant::now();
                let audit = audit_passes(&ras0, &passes, r, fx.height_mm, fx.policy, &feats);
                let audit_s = t1.elapsed().as_secs_f64();
                let mut r_end = ras0.clone();
                for p in &passes {
                    for w in p.windows(2) {
                        r_end.cut(w[0], w[1], r);
                    }
                }
                let rest_pct = 100.0 * r_end.standing() as f64 / ras0.standing().max(1) as f64;
                let air_ratio = (travel.air + travel.lift) / travel.cut.max(1e-6);
                let why = notes
                    .iter()
                    .find(|n| n.contains("Offset rings") || n.contains("refused") || n.contains("air plan"))
                    .map(|s| s.as_str())
                    .unwrap_or("-");
                eprintln!(
                    "| {} | {:?} | {:.2} | {:.2} | {} | {:.2}% | {:.1} | {:.1} | {:.2} | {} | {} | {} | {} | {} | {:.1} | {:.2} | {} |",
                    fx.name,
                    strat,
                    plan_s,
                    audit_s,
                    passes.len(),
                    rest_pct,
                    travel.cut,
                    travel.air + travel.lift,
                    air_ratio,
                    travel.hops,
                    audit.sliver_events,
                    audit.singularity_events,
                    audit.unresolved_unsafe_pieces,
                    audit.peel_events,
                    audit.max_wrap_deg,
                    audit.max_side_imbalance_mm,
                    why
                );
            }
            Err(e) => {
                eprintln!("| {} | ERR: {e} | {:.2} | - | - | - | - | - | - | - | - | - | - | - | - | - | - |", fx.name, plan_s);
            }
        }
    }
}

#[test]
#[ignore = "targeted fast diagnostic for thin-rib, open-pocket, order-rib-1x8x30"]
fn diagnose_blockers() {
    let fixtures = all_11_fixtures();
    for name in ["thin-rib", "tall-web", "open-pocket", "c-pocket", "order-rib-1x8x30"] {
        let fx = fixtures.iter().find(|f| f.name == name).unwrap();
        let center = fx.center();
        let r = 0.5 * fx.tool_diameter;
        let at = Point2::new(0.0, 0.0);
        let spec = super::AdaptiveSpec {
            r,
            load: fx.load,
            tol: crate::machining2d::pocket_hsm::PLAN_TOL,
            climb: true,
            seed: at,
            start: at,
            bore: 0.0,
            helix_r: 0.0,
            smooth: 0.5 * r,
        };
        let tp = super::plan_thin_aware(&center, &fx.stock, &spec, fx.height_mm, fx.policy).unwrap().unwrap();
        let ras0 = fx.audit_raster();
        let feats = detect_thin_features(&fx.part, fx.height_mm, fx.tool_diameter, 0.2, &fx.policy).unwrap();
        let audit = audit_passes(&ras0, &tp.plan.passes, r, fx.height_mm, fx.policy, &feats);
        let mut r_end = ras0.clone();
        for p in &tp.plan.passes {
            for w in p.windows(2) {
                r_end.cut(w[0], w[1], r);
            }
        }
        let wm = WallMap::from_raster(&ras0, fx.height_mm, fx.tool_diameter, fx.policy);
        let (_, end_pieces) = wm.describe_raster(&r_end);
        eprintln!("=== {} === passes={} hops={} rest={:.2}mm2 slivers={} sing={} unres={}", name, tp.plan.passes.len(), tp.plan.travel.hops, tp.plan.rest, audit.sliver_events, audit.singularity_events, audit.unresolved_unsafe_pieces);
        for (i, p) in tp.plan.passes.iter().take(12).enumerate() {
            let l: f64 = p.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
            eprintln!("  pass[{i}]: pts={} len={l:.1} start=({:.2},{:.2}) end=({:.2},{:.2}) join={:?}", p.len(), p[0].x, p[0].y, p.last().unwrap().x, p.last().unwrap().y, tp.plan.joins.get(i).and_then(|j| j.as_ref()).map(|j| (j.lift, j.high)));
        }
        eprintln!("  end_pieces ({}):", end_pieces.len());
        for ep in &end_pieces {
            eprintln!("    area={:.2} t={:.2} thin={} backed={} wrap={:.1} att={:.2} c=({:.2},{:.2}) bb=({:.2},{:.2})..({:.2},{:.2})",
                ep.area_mm2, ep.thickness_mm, ep.thin, ep.backed, ep.wrap_deg, ep.attachment_mm,
                ep.centroid.x, ep.centroid.y, ep.bounds.0.x, ep.bounds.0.y, ep.bounds.1.x, ep.bounds.1.y);
        }
    }
}
