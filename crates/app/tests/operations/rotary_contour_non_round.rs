//! #7175 slice 2: Rotary Contour on a part clamped on the stated A line
//! that is not a shape of revolution - the elliptical bar, the two-lobe
//! cam and the rounded-square bar of slice 1 (`rotary_parallel_non_round`),
//! each a prism along world X on the microARC 4's stated A line.
//!
//! What "right" means here, read independently of the kernel:
//!
//! - no cutting ball centre stands inside the part: the model point
//!   nearest each of nine points along every feed move's centre segment
//!   is at least the ball radius away, less a micron;
//! - the finish is whole at the samples: on the side wall (clear of the
//!   end faces by a ball radius), every facet centroid has a swept ball
//!   centre within the ball radius plus `LEFT`;
//! - the cut moves run round the axis, not along it: most feed moves
//!   hold their axial station (rings, not passes);
//! - the verify in the generation reports no blocking warning;
//! - a round bar on the same line keeps the whole-model judge and the
//!   waterline rings: its program is pinned by a digest read off the
//!   slice 1 head (f1c65d209) before this slice.
//!
//! Provenance: our own fixtures and commands. No vendor material
//! consulted.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::rotary_parallel_non_round::{
    HALF, LEFT, MICROARC, OFF_CENTRE, R, cam, centre, digest, ellipse, ellipsoid, feed_cuts, round, rounded_square, seg_dist, sphere,
};

/// The op's numbers.
fn contour() -> OpParams {
    OpParams::RotaryContour {
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(-4.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        picks: Default::default(),
    }
}

/// The part "bar" on the microARC 4 (A about X, stated), the stock from
/// the model (a finish pass), and the op "RC".
fn world_of(mesh: Vec<Triangle>) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, LoadMachine::builtin(&world, MICROARC).expect("machine"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(mesh)));
    let stock = StockShape::FromModel { source: "bar".into() };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let op = CreateOperation::new(&world, "RC", "BN-0600", SrcRef::Entity("bar".into()), contour()).expect("create");
    h.execute(&world, op);
    world
}

/// The op's generation, as the command runs it; Err is the refusal.
fn generate(world: &World) -> Result<Toolpath, String> {
    let cmd = GenerateOperation::new(world, "RC").map_err(|e| e.to_string())?;
    History::default().execute(world, cmd);
    let e = model::find_by_name(world, "RC").expect("op");
    let cached = model::toolpath_of(world, &e).expect("a cached path");
    let blocking: Vec<_> = cached.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "the program verifies with no blocking warning: {blocking:?}");
    Ok(cached.path)
}

/// The share of feed moves that hold their axial station (X) within a
/// micron: rings run round the axis.
fn ring_share(path: &Toolpath) -> f64 {
    let mut prev: Option<Point3> = None;
    let (mut feeds, mut flat) = (0usize, 0usize);
    for m in &path.moves {
        let c = centre(m.to, m.axis);
        if m.kind == MoveKind::Feed
            && let Some(p) = prev
        {
            feeds += 1;
            flat += usize::from((c.x - p.x).abs() < 1e-3);
        }
        prev = Some(c);
    }
    flat as f64 / feeds.max(1) as f64
}

/// The shape's whole-turn finish by rings, read independently of the
/// kernel; returns the most stock left on the sampled side wall.
fn rings_finish(name: &str, mesh: Vec<Triangle>) -> f64 {
    let path = generate(&world_of(mesh.clone())).unwrap_or_else(|e| panic!("{name}: the stated A line must carry the part: {e}"));
    assert!(
        path.notes.iter().any(|n| n.contains("Rotary Contour: the model is not a shape of revolution")),
        "{name}: the program says how it was planned: {:?}",
        path.notes
    );
    assert!(!path.notes.iter().any(|n| n.contains(OFF_CENTRE)), "{name}: a centred part gets no off-centre note: {:?}", path.notes);
    let share = ring_share(&path);
    assert!(share > 0.9, "{name}: the cut runs round the axis, {share:.3} of feeds hold their station");
    let cuts = feed_cuts(name, &mesh, &path);
    let mut worst = 0.0f64;
    for t in &mesh {
        let p = Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0);
        let on_wall = (t.a.x - t.b.x).abs() > 1e-9 || (t.a.x - t.c.x).abs() > 1e-9;
        if !on_wall || p.x.abs() > HALF - R - 0.5 {
            continue;
        }
        let near = cuts.iter().map(|&(a, b)| seg_dist(p, a, b)).fold(f64::INFINITY, f64::min);
        worst = worst.max(near - R);
    }
    assert!(worst <= LEFT, "{name}: the rings leave {worst:.4} mm of stock on the side wall (over {LEFT})");
    worst
}

#[test]
fn rotary_contour_rings_an_elliptical_bar_on_the_stated_a() {
    let left = rings_finish("ellipse", ellipse());
    eprintln!("ellipse: the most stock left on the side wall is {left:.4} mm");
}

#[test]
fn rotary_contour_rings_a_two_lobe_cam_on_the_stated_a() {
    let left = rings_finish("cam", cam());
    eprintln!("cam: the most stock left on the side wall is {left:.4} mm");
}

#[test]
fn rotary_contour_rings_a_rounded_square_bar_on_the_stated_a() {
    let left = rings_finish("rounded square", rounded_square());
    eprintln!("rounded square: the most stock left on the side wall is {left:.4} mm");
}

#[test]
fn a_round_bar_on_the_stated_a_keeps_its_contour_program() {
    let path = generate(&world_of(round())).expect("the round bar turns about the stated A");
    let d = digest(&path);
    assert_eq!(d, 0x81b6_ab1b_f550_8a2a, "the round bar's Contour program moved: {d:#x}");
    assert!(!path.notes.iter().any(|n| n.contains("not a shape of revolution")), "the round bar keeps the waterline rings");
}

#[test]
fn a_sphere_off_the_stated_a_is_refused_not_ringed() {
    let err = generate(&world_of(sphere(6.0, 0.5))).expect_err("a sphere off the line is refused");
    assert!(err.contains("disagree with the stated rotary line"), "{err}");
}

#[test]
fn an_elliptical_bar_off_the_stated_a_is_ringed_and_named() {
    let up = |q: Point3| Point3::new(q.x, q.y + 3.0, q.z);
    let mesh: Vec<Triangle> = ellipse().into_iter().map(|t| Triangle::new(up(t.a), up(t.b), up(t.c))).collect();
    let path = generate(&world_of(mesh.clone())).unwrap_or_else(|e| panic!("off-centre ellipse: {e}"));
    let note = path.notes.iter().find(|n| n.contains(OFF_CENTRE));
    assert!(note.is_some_and(|n| n.starts_with("Rotary Contour") && n.contains("3.000 mm from the part's centre")), "{:?}", path.notes);
    feed_cuts("off-centre ellipse", &mesh, &path);
}

#[test]
fn rotary_contour_rings_hold_the_stepover_on_an_ellipsoid() {
    // The ellipsoid (semi-axes 6 along the line, 8 and 4 across) curves
    // along the axis: rings one stepover apart along X stand farther
    // apart on its slopes, so the ladder must close them up. Every
    // segment stays clear of it, and away from the poles (|x| < 4.5)
    // every facet centroid has a swept centre within r + LEFT.
    let mesh = ellipsoid();
    let path = generate(&world_of(mesh.clone())).unwrap_or_else(|e| panic!("ellipsoid: {e}"));
    assert!(path.notes.iter().any(|n| n.contains("not a shape of revolution")), "{:?}", path.notes);
    let cuts = feed_cuts("ellipsoid", &mesh, &path);
    let mut worst = 0.0f64;
    for t in &mesh {
        let p = Point3::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0, (t.a.z + t.b.z + t.c.z) / 3.0);
        if p.x.abs() > 4.5 {
            continue;
        }
        let near = cuts.iter().map(|&(a, b)| seg_dist(p, a, b)).fold(f64::INFINITY, f64::min);
        worst = worst.max(near - R);
    }
    eprintln!("ellipsoid: the most stock left between the poles is {worst:.4} mm");
    assert!(worst <= LEFT, "ellipsoid: the rings leave {worst:.4} mm between the poles (over {LEFT})");
}

/// The elliptical bar with a square plate 30 mm across and 2 mm thick
/// standing on its +X end: no revolve, and a face the shank can reach.
fn flanged_ellipse() -> Vec<Triangle> {
    let mut f = ellipse();
    let (x0, x1, h) = (HALF, HALF + 2.0, 15.0);
    let p = |i: u8| Point3::new(if i & 1 == 0 { x0 } else { x1 }, if i & 2 == 0 { -h } else { h }, if i & 4 == 0 { -h } else { h });
    for [a, b, c, d] in [[0, 2, 6, 4], [1, 5, 7, 3], [0, 4, 5, 1], [2, 3, 7, 6], [0, 1, 3, 2], [4, 6, 7, 5]] {
        f.push(Triangle::new(p(a), p(b), p(c)));
        f.push(Triangle::new(p(a), p(c), p(d)));
    }
    f
}

#[test]
fn the_rings_stop_where_the_shank_would_reach_a_flange() {
    // The BN-0600's 8 mm shank is wider than its 6 mm ball, so the
    // radial drop's own argument does not cover it: rings beside the
    // plate would carry the shank into the plate's face. They stop
    // there, the note says why, and the verify (the real tool body)
    // finds nothing that blocks the post.
    let mesh = flanged_ellipse();
    let path = generate(&world_of(mesh.clone())).unwrap_or_else(|e| panic!("flanged ellipse: {e}"));
    assert!(path.notes.iter().any(|n| n.contains("shank or holder")), "the body stops are named: {:?}", path.notes);
    feed_cuts("flanged ellipse", &mesh, &path);
}
