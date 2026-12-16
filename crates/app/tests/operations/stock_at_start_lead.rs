//! #6555 (S2) with #7205: picked 2D Contour rings read the stock at the
//! start over the box of their first plan, its leads included. A band
//! beside the wall holds no lead that is longer than the band.
//! Provenance: original synthetic block (the fixture of
//! `stock_at_start_levels`).
//! Gate map: covers app::operation (generate, top_stock::level_stock),
//! motion::machining2d (arc_leads, levels).

use super::*;

/// `part` (top Z36) in a stock of 100 x 100 to Z47. A Face cuts the top of
/// the part to Z36.5, and two Outside rings (stock to leave 0 and 4, tool
/// 6) clear the band [0, 10] beside the wall. Then the ring under test,
/// with its lead.
fn ring_after_band(part: Mesh, lead: Lead) -> ClPath {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", part));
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
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None,
        stepover: 4.0, clearance_z: Height::fixed(60.0), cut_z: Height::fixed(36.5), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    run(&world, &mut history, "FacePart", SrcRef::Entity("part".into()), face);
    run(&world, &mut history, "Ring", source.clone(), ring(0.0, Lead::None));
    run(&world, &mut history, "Ring2", source.clone(), ring(4.0, Lead::None));
    run(&world, &mut history, "Lead", source, ring(0.0, lead))
}

/// How far the tool's edge goes past the wall, 30 mm from the centre (R3 tool).
fn reach_past_wall(path: &ClPath) -> f64 {
    path.moves.iter().map(|m| m.to.x.abs().max(m.to.y.abs())).fold(0.0, f64::max) + 3.0 - 30.0
}

/// A 14 mm linear lead runs along the tangent, so at the corner it goes
/// past the cleared band, where the stock stands at Z47. The level at Top
/// stays. The same ring with no lead stays in the cleared band, and its
/// level at Top goes: only the lead keeps it.
#[test]
fn a_lead_past_the_cleared_band_keeps_the_top_level() {
    let path = ring_after_band(block(), Lead::Linear { length: 14.0 });
    assert!(reach_past_wall(&path) > 12.0, "the lead leaves the cleared band: {}", reach_past_wall(&path));
    assert_eq!(levels(&path), vec![36.5, 36.0], "the stock under the lead still stands at Z47");
    let plain = ring_after_band(block(), Lead::None);
    assert!(reach_past_wall(&plain) < 7.0, "no lead stays in the band: {}", reach_past_wall(&plain));
    assert_eq!(levels(&plain), vec![36.0], "the ring alone runs over cleared stock");
}

/// The cost of the box read. Round a boss of R30 the ring sweeps
/// [30, 36] over cleared stock, but the corner of its box is 50.9 mm from
/// the centre, where the stock stands at Z47. The level at Top stays and
/// cuts only air: more material than the tool meets, never less.
#[test]
fn a_box_corner_past_a_cleared_round_band_keeps_an_air_level_at_top() {
    let path = ring_after_band(camcraft_app::geometry::cylinder(60.0, 36.0, 96), Lead::None);
    assert!(reach_past_wall(&path) < 7.0, "the ring stays in the cleared band: {}", reach_past_wall(&path));
    assert_eq!(levels(&path), vec![36.5, 36.0], "the corner of the box still stands at Z47");
}
