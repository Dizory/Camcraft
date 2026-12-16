//! #6555 (S2) with #7205: picked 2D Contour rings read the stock at the
//! start over the box of their first plan, its leads included. A band
//! beside the wall holds no lead that is longer than the band.
//! Provenance: original synthetic block (the fixture of
//! `stock_at_start_levels`).
//! Gate map: covers app::operation (generate, top_stock::level_stock),
//! motion::machining2d (arc_leads, levels).

use super::*;

/// The block of 60 x 60 in a stock of 100 x 100 to Z47. Two Outside rings
/// (stock to leave 0 and 4, tool 6) clear the band [0, 10] beside the
/// wall; `face_part` also cuts the top of the block to Z36.5. Then the
/// ring under test, with its lead.
fn ring_after_band(lead: Lead, face_part: bool) -> ClPath {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", block()));
    let wide = StockShape::Box { dx: 100.0, dy: 100.0, dz: 47.0 };
    history.execute(&world, SetStock::new(&world, wide, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let source = pocket_source(&world);
    let ring = |leave: f64, with: Lead| {
        let mut p = rings();
        if let OpParams::Contour { stock_to_leave, lead, side, .. } = &mut p {
            (*stock_to_leave, *lead, *side) = (leave, with, Side::Outside);
        }
        p
    };
    if face_part {
        let face = OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None,
            stepover: 4.0, clearance_z: Height::fixed(60.0), cut_z: Height::fixed(36.5), top_z: None, stepdown: None,
            feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        };
        run(&world, &mut history, "FacePart", SrcRef::Entity("part".into()), face);
    }
    run(&world, &mut history, "Ring", source.clone(), ring(0.0, Lead::None));
    run(&world, &mut history, "Ring2", source.clone(), ring(4.0, Lead::None));
    run(&world, &mut history, "Lead", source, ring(0.0, lead))
}

/// How far the tool's edge goes past the wall of the block (R3 tool).
fn reach_past_wall(path: &ClPath) -> f64 {
    path.moves.iter().map(|m| m.to.x.abs().max(m.to.y.abs())).fold(0.0, f64::max) + 3.0 - 30.0
}

/// A 14 mm linear lead runs along the tangent, so at the corner it goes
/// past the cleared band, where the stock stands at Z47. The level at Top
/// stays. The same ring with no lead stays in the cleared band, and its
/// level at Top goes: only the lead keeps it.
#[test]
fn a_lead_past_the_cleared_band_keeps_the_top_level() {
    let path = ring_after_band(Lead::Linear { length: 14.0 }, true);
    assert!(reach_past_wall(&path) > 12.0, "the lead leaves the cleared band: {}", reach_past_wall(&path));
    assert_eq!(levels(&path), vec![36.5, 36.0], "the stock under the lead still stands at Z47");
    let plain = ring_after_band(Lead::None, true);
    assert!(reach_past_wall(&plain) < 7.0, "no lead stays in the band: {}", reach_past_wall(&plain));
    assert_eq!(levels(&plain), vec![36.0], "the ring alone runs over cleared stock");
}

/// The cost of the box read: the box also holds the stock over the part
/// inside the ring. With only the band cleared, the level at Top stays,
/// and it can cut air. That is more material than the tool meets, never
/// less.
#[test]
fn a_cleared_band_round_uncut_stock_keeps_the_top_level() {
    let path = ring_after_band(Lead::None, false);
    assert_eq!(levels(&path), vec![36.5, 36.0], "the stock over the block still stands at Z47");
}
