//! #6555 (S2): the 2D level arms read the stock at the start - a level at
//! Top that an earlier Face already cut goes, a ladder whose stock top is
//! also a motion height keeps the raw stock, and a stock that cannot be
//! proven keeps the raw stock with a named note.
//! Provenance: original synthetic blocks (the #5641 fixture of
//! `carried_stock_depths`).
//! Gate map: covers app::operation (generate, top_stock::level_stock,
//! drill_prior), sim::stock_sim (at_start_level), motion::machining2d
//! (levels, circular_levels).

use super::*;
use camcraft_app::geo2d::Point2;
use camcraft_app::machining2d::{AdaptiveMethod, AdaptiveTrochParams, PassStart};
use camcraft_app::stock_sim::STOCK_AT_START_NOTE;

fn block() -> Mesh {
    cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 36.0))
}

fn offset() -> OpParams {
    OpParams::Offset2D {
        blend_radius: None,
        blend_turns: false,
        links: camcraft_app::links::Links::PLANAR,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: None,
        top_z: Height::fixed(36.5),
        bottom_z: Height::fixed(36.0),
        stepdown: 6.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        tilt: None,
        corner_relief: Default::default(),
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

fn adaptive(method: AdaptiveMethod) -> OpParams {
    OpParams::Adaptive2D {
        rest: None,
        blend_radius: None,
        blend_turns: false,
        links: camcraft_app::links::Links::PLANAR,
        tilt: None,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: Some(Height::fixed(52.0)),
        top_z: Height::fixed(36.5),
        bottom_z: Height::fixed(36.0),
        stepdown: 6.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        method,
        troch: AdaptiveTrochParams::default(),
        corner_relief: Default::default(),
        pass_start: Default::default(),
        picks: Default::default(),
    }
}

fn circular(pass_start: PassStart) -> OpParams {
    OpParams::Circular {
        pass_start,
        links: camcraft_app::links::Links::PLANAR,
        center: Point2::new(0.0, 0.0),
        radius: 10.0,
        vault: false,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: None,
        top_z: Height::fixed(36.5),
        bottom_z: Height::fixed(36.0),
        stepdown: 6.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        tilt: None,
        picks: Default::default(),
    }
}

fn rings() -> OpParams {
    let mut p = contour();
    if let OpParams::Contour { top_z, bottom_z, stepdown, .. } = &mut p {
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(36.5), Height::fixed(36.0), 6.0);
    }
    p
}

/// The levels of `params` on the block's top face, with a Face to Z36.5
/// ahead (`faced`) or with nothing ahead.
fn levels_of(name: &str, params: OpParams, faced_ahead: bool) -> (Vec<f64>, Vec<String>) {
    let (world, mut history) = prepared(block(), faced_ahead.then_some(36.5));
    let source = match &params {
        OpParams::Circular { .. } => SrcRef::Entity("part".into()),
        _ => pocket_source(&world),
    };
    let path = run(&world, &mut history, name, source, params);
    (levels(&path), path.notes)
}

fn no_note(notes: &[String]) -> bool {
    notes.iter().all(|n| !n.starts_with(STOCK_AT_START_NOTE))
}

#[test]
fn each_level_arm_omits_the_top_level_an_earlier_face_cut() {
    let arms = [
        ("Offset", offset()),
        ("Adaptive", adaptive(AdaptiveMethod::Spiral)),
        ("Circular", circular(PassStart::Auto)),
        ("Contour", rings()),
    ];
    for (name, params) in arms {
        let (cold, notes) = levels_of(name, params.clone(), false);
        assert_eq!(cold, vec![36.5, 36.0], "{name}: with nothing ahead the raw stock keeps the level at Top");
        assert!(no_note(&notes), "{name}: {notes:?}");
        let (faced, notes) = levels_of(name, params, true);
        assert_eq!(faced, vec![36.0], "{name}: the Face ahead already cut Z36.5");
        assert!(no_note(&notes), "{name}: a proven read has no note: {notes:?}");
    }
}

/// Rev 2 item 1: the left-standing grid is no proof of air (a wall
/// thinner than one cell can stand between two cut centres). A stock top
/// that is also a motion height - a forced Circular's ring start and
/// retract filter, a Trochoidal Adaptive's plunge start - keeps the raw
/// stock, so it never lowers a rapid into such a wall.
#[test]
fn a_stock_top_that_is_also_a_motion_height_keeps_the_raw_stock() {
    for (name, params) in [("Circular", circular(PassStart::Inside)), ("Adaptive", adaptive(AdaptiveMethod::Trochoidal))] {
        let (cold, _) = levels_of(name, params.clone(), false);
        let (faced, notes) = levels_of(name, params, true);
        assert_eq!(faced, cold, "{name}: the read never moves a motion height");
        assert!(faced.iter().any(|z| (*z - 36.5).abs() < 1e-6), "{name}: {faced:?}");
        assert!(no_note(&notes), "{name}: an exempt ladder has no note: {notes:?}");
    }
}

/// A stock made from a mesh has no analytic cover: the raw stock stands,
/// and the path says why.
#[test]
fn a_mesh_stock_keeps_the_raw_top_with_a_named_note() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", block()));
    let blank = cube(Point3::new(-32.0, -32.0, 0.0), Point3::new(32.0, 32.0, 47.0));
    history.execute(&world, ImportModel::from_mesh("blank", blank));
    let stock = camcraft_app::stock::StockShape::FromModel { source: "blank".into() };
    history.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(60.0),
        cut_z: Height::fixed(36.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    run(&world, &mut history, "Face", SrcRef::Stock, face);
    let source = pocket_source(&world);
    let path = run(&world, &mut history, "Offset", source, offset());
    assert_eq!(levels(&path), vec![36.5, 36.0], "unproven: the raw stock keeps the level at Top");
    let said: Vec<_> = path.notes.iter().filter(|n| n.starts_with(STOCK_AT_START_NOTE)).collect();
    assert_eq!(said.len(), 1, "{:?}", path.notes);
    assert!(said[0].contains("mesh"), "{said:?}");
}
