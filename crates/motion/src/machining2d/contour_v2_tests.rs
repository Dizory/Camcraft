//! #7774 laws of the V2 2D Contour: the walls are cut only where earlier
//! passes show them cleared, and each option that V2 does not honour is
//! refused by name. Provenance: our own tests over plane geometry of a
//! round pocket.

use super::*;
use crate::approach::Approach;
use crate::geo2d::Loop;

const R_WALL: f64 = 20.0;
const R_TOOL: f64 = 3.0;
const N: usize = 360;

fn circle(r: f64) -> Vec<Point2> {
    (0..N)
        .map(|k| {
            let a = std::f64::consts::TAU * (k as f64) / (N as f64);
            Point2::new(r * a.cos(), r * a.sin())
        })
        .collect()
}

fn walls() -> Region {
    Region::new(vec![Loop::new(circle(R_WALL)).expect("loop")]).expect("region")
}

/// One ring of feeds at `z` through the first `upto` points of the circle.
fn ring(r: f64, z: f64, upto: usize) -> Vec<Move> {
    let mut pts = circle(r);
    pts.push(pts[0]);
    pts.truncate(upto);
    let at = |p: &Point2| Point3::new(p.x, p.y, z);
    let mut b = PathBuilder::new(at(&pts[0]));
    for p in &pts[1..] {
        b.push(MoveKind::Feed, at(p), Some(500.0));
    }
    b.finish().moves
}

/// A roughing that leaves `leave` on the wall at `z`: rings at most one
/// tool diameter apart, the innermost over the centre.
fn roughing(leave: f64, z: f64) -> WallPass {
    let outer = R_WALL - R_TOOL - leave;
    let moves = [2.5, 7.0, 12.0, outer].iter().flat_map(|&r| ring(r, z, N + 1)).collect();
    WallPass { moves, leave }
}

fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R_TOOL,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -5.0,
        stepdown: 5.0,
        stock_solid: None,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Arc { radius: 3.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
    }
}

fn refusal(cp: &ContourParams, passes: &[WallPass]) -> String {
    match contour_v2(cp, &walls(), passes) {
        Ok(p) => panic!("must be refused, got {} moves", p.moves.len()),
        Err(e) => e.to_string(),
    }
}

/// The cut points of a path at `z`, arcs sampled.
fn cut_points(path: &Toolpath, z: f64) -> Vec<Point2> {
    path.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-9 && (m.from.z - z).abs() < 1e-9)
        .flat_map(|m| flattened(m).expect("xy"))
        .collect()
}

#[test]
fn a_roughed_round_wall_gets_a_lap_to_the_wall_on_each_level() {
    let cp = ContourParams { stepdown: 2.5, ..params() };
    let path = contour_v2(&cp, &walls(), &[roughing(0.2, -5.0)]).expect("roughed");
    for z in [-2.5, -5.0] {
        let pts = cut_points(&path, z);
        let far = pts.iter().map(|p| p.x.hypot(p.y)).fold(0.0_f64, f64::max);
        assert!(far <= R_WALL - R_TOOL + 0.005, "no gouge: the tool centre reaches {far}");
        // No rest: the lap comes to the wall in each direction.
        for k in 0..72 {
            let a = std::f64::consts::TAU * f64::from(k) / 72.0;
            let wall = Point2::new(R_WALL * a.cos(), R_WALL * a.sin());
            let near = pts.iter().map(|p| (p.x - wall.x).hypot(p.y - wall.y)).fold(f64::INFINITY, f64::min);
            assert!(near <= R_TOOL + 0.01, "rest at {k}: {near}");
        }
    }
    // Rapids move across only at or above the retract plane.
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Rapid) {
        let across = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
        assert!(!across || (m.from.z >= cp.retract_z && m.to.z >= cp.retract_z), "{m:?}");
    }
}

#[test]
fn a_wall_that_no_earlier_pass_cleared_is_refused() {
    let cp = params();
    assert!(refusal(&cp, &[]).contains(V2_NOT_ROUGHED));
    // A roughing above the level proves nothing at the level.
    assert!(refusal(&cp, &[roughing(0.2, -2.0)]).contains(V2_NOT_ROUGHED));
    // Stated leave 0.2, but the outer ring stands 2 mm short of it.
    let short = WallPass { leave: 0.2, ..roughing(2.2, -5.0) };
    assert!(refusal(&cp, &[short]).contains(V2_NOT_ROUGHED));
    // Only half of the wall band was roughed.
    let mut half = roughing(0.2, -5.0);
    half.moves = [2.5, 7.0, 12.0].iter().flat_map(|&r| ring(r, -5.0, N + 1)).collect();
    half.moves.extend(ring(R_WALL - R_TOOL - 0.2, -5.0, N / 2));
    assert!(refusal(&cp, &[half]).contains(V2_NOT_ROUGHED));
}

#[test]
fn each_option_that_v2_does_not_honour_is_refused_by_name() {
    let base = params();
    let links = |l: Links| ContourParams { links: l, ..base.clone() };
    let approach = |a: Approach| links(Links { approach: a, ..Links::PLANAR });
    let cases = [
        (ContourParams { side: Side::Outside, ..base.clone() }, "outside contour"),
        (ContourParams { climb: false, ..base.clone() }, "conventional"),
        (ContourParams { stock_to_leave: 0.1, ..base.clone() }, "stock to leave"),
        (ContourParams { tab_count: 2, ..base.clone() }, "tabs"),
        (ContourParams { entry: Entry3D::Ramp, ..base.clone() }, "a ramp entry"),
        (ContourParams { entry: Entry3D::Helix, ..base.clone() }, "a helix entry"),
        (ContourParams { entry: Entry3D::Arc, ..base.clone() }, "an arc entry"),
        (ContourParams { blend_turns: true, ..base.clone() }, "blends"),
        (
            ContourParams {
                picks: crate::path_picks::PathPicks {
                    start: vec![crate::path_picks::PathPick::xy(Point2::new(0.0, 0.0))],
                    ..Default::default()
                },
                ..base.clone()
            },
            "picked start point",
        ),
        (
            ContourParams {
                picks: crate::path_picks::PathPicks {
                    exit: vec![crate::path_picks::PathPick::xy(Point2::new(0.0, 0.0))],
                    ..Default::default()
                },
                ..base.clone()
            },
            "picked exit point",
        ),
        (ContourParams { lead: Lead::None, ..base.clone() }, "Arc lead only: no lead"),
        (ContourParams { lead: Lead::Linear { length: 3.0 }, ..base.clone() }, "Arc lead only: the Linear lead"),
        (ContourParams { lead: Lead::Tangential { radius: 3.0 }, ..base.clone() }, "Arc lead only: the Tangential lead"),
        (ContourParams { lead: Lead::Perpendicular { length: 3.0 }, ..base.clone() }, "Arc lead only: the Perpendicular lead"),
        (links(Links { level: Link::KeepDown, ..Links::PLANAR }), "between levels"),
        (links(Links { pass: Link::KeepDown, ..Links::PLANAR }), "between passes"),
        (links(Links { transition: Some(Entry3D::Helix), ..Links::PLANAR }), "level transition"),
        (approach(Approach { compensation: Compensation::Control, ..Approach::DEFAULT }), "compensation"),
        (approach(Approach { overlap: 1.0, ..Approach::DEFAULT }), "approach setting overlap"),
        (approach(Approach { lead_out: Some(Lead::Linear { length: 2.0 }), ..Approach::DEFAULT }), "approach setting lead-out shape"),
        (approach(Approach { ext_in: 1.0, ..Approach::DEFAULT }), "approach setting extension in"),
        (approach(Approach { ext_out: 1.0, ..Approach::DEFAULT }), "approach setting extension out"),
        (approach(Approach { lead_feed_pct: 50.0, ..Approach::DEFAULT }), "approach setting lead feed"),
        (approach(Approach { ramp_angle: Approach::DEFAULT.ramp_angle + 1.0, ..Approach::DEFAULT }), "approach setting ramp"),
        (approach(Approach { helix_cw: !Approach::DEFAULT.helix_cw, ..Approach::DEFAULT }), "approach setting helix"),
        (approach(Approach { level_exit_arc: true, ..Approach::DEFAULT }), "approach setting level lead-out arc"),
    ];
    for (cp, name) in cases {
        let text = refusal(&cp, &[roughing(0.2, -5.0)]);
        assert!(text.contains(name) && !text.contains(V2_NOT_ROUGHED), "{name}: {text}");
    }
}
