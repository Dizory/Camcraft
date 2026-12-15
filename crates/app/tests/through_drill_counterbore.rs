//! #6545: the program sim's gouge refusal names the operations whose moves
//! reach the convicted cell, and a Drill that breaks through a web into a
//! counterbore the model already removes is no gouge at all.
//! #7091: a true-size drill in a coarse through hole (the import's chords
//! stand inside the true circle) is no gouge, in one setup and across a
//! flipped second setup; a drill off its hole still is.
//!
//! Gate map (#6545): covers app::posting (sim_clause) through
//! app::posting_sim (the gouge clause and its op naming) and
//! app::stock_sim (the column verdict, and #7091's through-bore credit).
//!
//! Provenance: our own plate fixture, a 40 mm block with a hole from the top
//! that opens into a wider counterbore from the bottom (round holes as
//! inscribed n-gons, as an import hands them over). The issue's own MCP run
//! of the public plate found the false-gouge guess wrong (see the decision
//! file); no vendor material.

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Mesh;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::sim_clause;
use camcraft_app::schema::Location;
use camcraft_app::setup_align::{AlignPreset, parts_facets_in};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

mod common;
use common::solid_part::{cap, circle, rect, walls};

/// Plate 40 x 40 x 15: a Ø5.5 hole from the top (web 8.25..15) opening into a
/// Ø9 counterbore from the bottom (0..8.25); a blind hole when `blind`.
fn plate(blind: bool) -> Mesh {
    let o = rect(-20.0, -20.0, 20.0, 20.0);
    let h = circle((0.0, 0.0), 2.75, 96);
    let cb = circle((0.0, 0.0), 4.5, 96);
    let mut f = Vec::new();
    walls(&o, 0.0, 15.0, true, &mut f);
    cap(&o, Some(&h), 15.0, true, &mut f);
    walls(&h, 8.25, 15.0, false, &mut f);
    if blind {
        cap(&h, None, 8.25, true, &mut f);
        cap(&o, None, 0.0, false, &mut f);
    } else {
        cap(&cb, Some(&h), 8.25, false, &mut f);
        walls(&cb, 0.0, 8.25, false, &mut f);
        cap(&o, Some(&cb), 0.0, false, &mut f);
    }
    Mesh::from_facets(f)
}

fn drill_op(at: (f64, f64), through: bool, bottom: Option<f64>) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(22.0),
        bottom_z: bottom.map(Height::fixed),
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 130.0,
        plunge_feed: 100.0,
        holes: vec![Hole {
            xy: Point2::new(at.0, at.1),
            radius: 2.75,
            entry_z: 15.0,
            floor_z: if through { 0.0 } else { 8.25 },
            through,
            stepped: false,
        }],
        cross: Vec::new(),
        picks: Default::default(),
    }
}

fn world_with(mesh: Mesh) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let loc = Location { pos: camcraft_app::geometry::Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, loc).expect("stock"));
    let mut t = catalog().into_iter().find(|(n, _)| *n == "DR-0550").map(|(_, t)| t).expect("catalog");
    t.flute_len = 30.0; // reach past the 15 mm part: the reach law speaks first otherwise
    h.execute(&world, AddTool::new(&world, "DR-0550", t).expect("tool"));
    (world, h)
}

fn add(world: &World, h: &mut History, name: &str, params: OpParams) {
    h.execute(world, CreateOperation::new(world, name, "DR-0550", SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = model::find_by_name(world, name).expect("op");
    assert!(model::toolpath_of(world, &e).is_some(), "{name} carries a cached path");
}

#[test]
fn a_through_drill_that_breaks_into_the_modelled_counterbore_is_no_gouge() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D1", drill_op((0.0, 0.0), true, None));
    let clause = sim_clause(&world);
    assert_eq!(clause.problem, None, "the drill exits into volume the model removes: {clause:?}");
}

#[test]
fn a_drill_off_its_hole_is_a_gouge_that_names_its_operation_and_position() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D1", drill_op((6.0, 0.0), true, None));
    let problem = sim_clause(&world).problem.expect("a cut into the web is refused");
    assert!(problem.starts_with("gouge: program cuts below the model in "), "{problem}");
    assert!(problem.contains(" at ("), "the position stays: {problem}");
    assert!(problem.contains("reached by D1"), "the operation is named: {problem}");
}

#[test]
fn a_drill_past_a_blind_floor_names_its_operation() {
    let (world, mut h) = world_with(plate(true));
    add(&world, &mut h, "D1", drill_op((0.0, 0.0), false, Some(5.0)));
    let problem = sim_clause(&world).problem.expect("a cut under the blind floor is refused");
    assert!(problem.contains("reached by D1"), "{problem}");
}

#[test]
fn only_the_operation_that_reaches_the_cell_is_named() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D2", drill_op((0.0, 0.0), true, None));
    add(&world, &mut h, "D1", drill_op((6.0, 0.0), true, None));
    let problem = sim_clause(&world).problem.expect("the off-hole drill is refused");
    assert!(problem.contains("reached by D1"), "{problem}");
    assert!(!problem.contains("D2"), "the clean drill is not blamed: {problem}");
}

/// Plate 40 x 40 x 15 with one Ø5.5 hole at `c` as a 12-gon: its chords
/// stand up to 0.094 mm inside the true circle (#7091); blind at 8.25
/// when `blind`.
fn coarse_plate(c: (f64, f64), blind: bool) -> Mesh {
    let o = rect(-20.0, -20.0, 20.0, 20.0);
    let h = circle(c, 2.75, 12);
    let mut f = Vec::new();
    walls(&o, 0.0, 15.0, true, &mut f);
    cap(&o, Some(&h), 15.0, true, &mut f);
    if blind {
        walls(&h, 8.25, 15.0, false, &mut f);
        cap(&h, None, 8.25, true, &mut f);
        cap(&o, None, 0.0, false, &mut f);
    } else {
        walls(&h, 0.0, 15.0, false, &mut f);
        cap(&o, Some(&h), 0.0, false, &mut f);
    }
    Mesh::from_facets(f)
}

const HOLE: (f64, f64) = (6.0, 10.0);

/// The through holes the recogniser finds on the parts in `setup`'s frame.
fn holes_in(world: &World, setup: Option<&str>) -> Vec<(f64, f64)> {
    let (holes, _, _) = camcraft_app::drilling::analyze(&parts_facets_in(world, setup));
    holes.iter().filter(|h| h.through).map(|h| (h.xy.x, h.xy.y)).collect()
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).hypot(a.1 - b.1) < 1e-6
}

#[test]
fn a_true_size_drill_in_a_coarse_through_hole_is_no_gouge() {
    let (world, mut h) = world_with(coarse_plate(HOLE, false));
    let found = holes_in(&world, None);
    assert!(found.len() == 1 && near(found[0], HOLE), "the drill position is the model's hole: {found:?}");
    add(&world, &mut h, "D1", drill_op(HOLE, true, None));
    let clause = sim_clause(&world);
    assert_eq!(clause.problem, None, "the chord band is the hole, not the part: {clause:?}");
}

#[test]
fn a_drill_off_a_coarse_hole_is_still_a_gouge() {
    let (world, mut h) = world_with(coarse_plate(HOLE, false));
    add(&world, &mut h, "D1", drill_op((HOLE.0 + 0.4, HOLE.1), true, None));
    let problem = sim_clause(&world).problem.expect("a cut past the true circle is refused");
    assert!(problem.starts_with("gouge: program cuts below the model in "), "{problem}");
    assert!(problem.contains("reached by D1"), "{problem}");
}

#[test]
fn a_true_size_drill_past_a_coarse_blind_floor_is_still_a_gouge() {
    let (world, mut h) = world_with(coarse_plate(HOLE, true));
    add(&world, &mut h, "D1", drill_op(HOLE, false, Some(5.0)));
    let problem = sim_clause(&world).problem.expect("a blind hole's floor is part");
    assert!(problem.contains("reached by D1"), "{problem}");
}

/// Setup1 drills the coarse hole from the top; Setup2 holds the part
/// flipped about X and drills `back` (the hole as Setup2 sees it, when
/// `None`) from the other side.
fn flipped(back: Option<(f64, f64)>) -> (World, (f64, f64)) {
    let (world, mut h) = world_with(coarse_plate(HOLE, false));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    let top = holes_in(&world, Some("Setup1"));
    assert!(top.len() == 1 && near(top[0], HOLE), "Setup1 frame: {top:?}");
    add(&world, &mut h, "D1", drill_op(top[0], true, None));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    let loc = Location { pos: camcraft_app::geometry::Point3::new(0.0, 0.0, -5.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, loc).expect("stock"));
    let seen = holes_in(&world, Some("Setup2"));
    assert_eq!(seen.len(), 1, "Setup2 frame: {seen:?}");
    add(&world, &mut h, "D2", drill_op(back.unwrap_or(seen[0]), true, None));
    (world, seen[0])
}

#[test]
fn a_flipped_second_setup_drilling_the_coarse_hole_from_both_sides_is_no_gouge() {
    let (world, back) = flipped(None);
    assert!(near(back, (HOLE.0, -HOLE.1)), "a flip about X mirrors Y about the part's centre: {back:?}");
    let clause = sim_clause(&world);
    assert_eq!(clause.problem, None, "each setup is judged in its own frame: {clause:?}");
}

#[test]
fn a_flipped_setup_that_drills_at_the_unflipped_position_is_a_gouge() {
    let (world, _) = flipped(Some(HOLE));
    let problem = sim_clause(&world).problem.expect("Setup2 has no hole at the Setup1 position");
    assert!(problem.starts_with("gouge: program cuts below the model in "), "{problem}");
}
