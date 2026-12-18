//! #3756: Bore's rings ride the shared circle ring set (#3755): the cut
//! posts as exact G2/G3 half-turn arcs at the ring radii (the #1558
//! law, never a fixed 256-chord polygon), and the rings of one level
//! are linked at depth by the ring law (#3747/#5872) - no lift between
//! the rings of a level; a lift happens only where the link cannot be
//! proved, and the tally names the reason on the path.
//!
//! Provenance: our own tests over the kernel's circle law (standard
//! circular interpolation, RS-274 G2/G3); no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (bore, circular, ring_links).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{BoreHole, BoreParams, bore};

const C: Point2 = Point2 { x: 5.0, y: 5.0 };

/// One blind Ø20 hole at (5, 5), top 0, floor -4, a Ø6 square end mill,
/// one level (the 8 mm stepdown covers the 4 mm depth in one step),
/// plunge entry: three rings at 7/3, 14/3 and 7 mm (rc = 10 - 3 = 7,
/// step = 0.8 * 3 = 2.4, count = ceil(7 / 2.4) = 3).
fn params() -> BoreParams {
    BoreParams {
        holes: vec![BoreHole {
            xy: C,
            radius: 10.0,
            top_z: 0.0,
            floor_z: -4.0,
            through: false,
            stepped: false,
        }],
        tool_diameter: 6.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown: 8.0,
        through_allowance: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        feed: 500.0,
        plunge_feed: 250.0,
        climb: true,
        tolerance: 0.01,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        links: Links::PLANAR,
        strategy: Default::default(),
    }
}

/// The ring radii of the one level, innermost to the wall.
const RING_RADII: [f64; 3] = [7.0 / 3.0, 14.0 / 3.0, 7.0];

/// The level's plane: the single cut level of the fixture.
const Z: f64 = -4.0;

fn path() -> Toolpath {
    bore(&params()).expect("a legal bore")
}

fn rad(m: &Move, q: camcraft_motion::geometry::Point3) -> f64 {
    let c = m.arc.map_or(C, |a| a.center);
    (q.x - c.x).hypot(q.y - c.y)
}

/// #3756, first pin: a bore with 3 rings has 0 lifts between rings on
/// one level. Between the level's first and last planar feed every move
/// stays at the level's Z - the ring arcs and the ring-law link arcs are
/// planar feeds; a lift (a retract, a hop, a clearance climb) posts a
/// move whose end stands above the plane.
#[test]
fn bore_rings_link_at_depth() {
    let t = path();
    let idx: Vec<usize> = t
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            m.kind == MoveKind::Feed && (m.from.z - Z).abs() < 1e-9 && (m.to.z - Z).abs() < 1e-9
        })
        .map(|(i, _)| i)
        .collect();
    assert!(idx.len() >= 2, "the level's rings feed at Z {Z}: {:?}", t.moves);
    let (lo, hi) = (*idx.first().expect("non-empty"), *idx.last().expect("non-empty"));
    for m in &t.moves[lo..=hi] {
        assert!(
            m.to.z <= Z + 1e-9,
            "a lift between the rings of the level at Z {Z}: {m:?}"
        );
    }
    // A lift that the ring law cannot prove is named on the path; none
    // is proved-away here, so no lift note stands.
    assert!(
        t.notes.iter().all(|n| !n.starts_with("link: the tool lifted")),
        "no link lifted: {:?}",
        t.notes
    );
}

/// #3756, second pin: the posted rings are G2/G3 arcs at the same radii
/// as before - two exact half-turns about the hole centre per ring (the
/// shared `ring_walk`, as Circular #1558/#3755), never the fixed
/// 256-chord polygon; the rings join at depth by the ring law's tangent
/// link arcs, planar and in the climb sense.
#[test]
fn bore_rings_are_arcs() {
    for climb in [true, false] {
        let mut p = params();
        p.climb = climb;
        let t = bore(&p).expect("a legal bore");
        let ring_arcs: Vec<&Move> = t
            .moves
            .iter()
            .filter(|m| m.arc.is_some_and(|a| (a.center.x - C.x).hypot(a.center.y - C.y) < 1e-9))
            .collect();
        // 3 rings x 2 half-turns, one level.
        assert_eq!(ring_arcs.len(), 6, "climb {climb}: {:?}", ring_arcs);
        for m in &ring_arcs {
            let a = m.arc.expect("arc");
            assert_eq!(m.kind, MoveKind::Feed);
            // Old travel: CCW for climb, CW otherwise.
            assert_eq!(a.ccw, climb, "direction");
            let (r0, r1) = (rad(m, m.from), rad(m, m.to));
            assert!((r0 - r1).abs() < 2e-6, "endpoints on one circle: {r0} {r1}");
            assert!(
                RING_RADII.iter().any(|&q| (r0 - q).abs() < 2e-6),
                "ring radius {r0}, expected one of {RING_RADII:?}"
            );
            assert!(m.from.z == m.to.z && (m.from.z - Z).abs() < 1e-9, "a ring is planar");
            // A half turn: the endpoints stand diametrically opposite.
            let d = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            assert!((d - 2.0 * r0).abs() < 4e-6, "half turn: chord {d} on radius {r0}");
        }
        // The two ring-to-ring links are tangent arcs at depth (#5872):
        // planar feeds about a centre off the hole axis.
        let link_arcs: Vec<&Move> = t
            .moves
            .iter()
            .filter(|m| {
                m.kind == MoveKind::Feed
                    && m.arc.is_some_and(|a| (a.center.x - C.x).hypot(a.center.y - C.y) >= 1e-9)
                    && (m.from.z - Z).abs() < 1e-9
                    && (m.to.z - Z).abs() < 1e-9
            })
            .collect();
        assert_eq!(link_arcs.len(), 2, "climb {climb}: the two links are arcs at depth");
        for m in &link_arcs {
            let a = m.arc.expect("link arc");
            assert_eq!(a.ccw, climb, "link direction");
        }
    }
}