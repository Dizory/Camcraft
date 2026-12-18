//! The program ahead of an operation in a TURNED carried setup is read
//! from the carried-body cache (#321), not swept again from the origin
//! block on every generation. A 60 x 60 x 16 plate faced and contoured in
//! Setup1, stood on its edge in Setup2 with "what Setup1 leaves behind"
//! as its stock, contoured there in levels; regenerating Setup2's contour
//! with nothing upstream changed must not sweep Setup1's cuts through the
//! turn again.
//! Provenance: our own fixtures (setup_carry_side.rs's faced plate) over
//! plain re-clamp practice; no vendor material consulted.
//!
//! Gate map: covers app::rest (prior_plan, PriorPlan::simulate,
//! carried_prior_sweeps), app::rest::carried_cache (body, computes) on a
//! turned chain, app::operation::top_stock (the 2D ladder's prior read).
//! Lane shape (M4.4): all tests here run in seconds.

use std::time::Instant;

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::rest::{carried_body_computes, carried_prior_sweeps};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::parts_facets_in;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0400-2FL";

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(cut_z + 30.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn contour(top: f64, bottom: f64) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(top + 30.0),
        retract_z: Height::fixed(top + 5.0),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn generate(world: &World, h: &mut History, name: &str) {
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// Setup1 faces the plate to 16 and contours it; Setup2 turns the parts
/// by `deg` and contours the part's new top 6 mm down in levels (Contour2,
/// generated once).
fn document(deg: [f64; 3]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 66.0, dy: 66.0, dz: 20.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face(16.0)).expect("create"));
    generate(&world, &mut h, "Face1");
    let c1 = CreateOperation::new(&world, "Contour1", TOOL, SrcRef::Entity("part".into()), contour(16.0, 4.0)).expect("create");
    h.execute(&world, c1);
    generate(&world, &mut h, "Contour1");
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", deg).expect("turn"));
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    let top = parts_facets_in(&world, Some("Setup2")).iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
    let c2 = CreateOperation::new(&world, "Contour2", TOOL, SrcRef::Entity("part".into()), contour(top, top - 6.0)).expect("create");
    h.execute(&world, c2);
    generate(&world, &mut h, "Contour2");
    (world, h)
}

fn regenerate_reads_the_cache(deg: [f64; 3]) {
    let (world, mut h) = document(deg);
    let (b0, s0) = (carried_body_computes(), carried_prior_sweeps());
    let t = Instant::now();
    generate(&world, &mut h, "Contour2");
    generate(&world, &mut h, "Contour2");
    let took = t.elapsed();
    eprintln!("turn {deg:?}: two regenerates {took:?}; carried bodies computed {}, priors swept from the origin block {}",
        carried_body_computes() - b0, carried_prior_sweeps() - s0);
    assert_eq!(carried_body_computes(), b0, "a regenerate with nothing upstream changed computed a carried body");
    assert_eq!(
        carried_prior_sweeps(),
        s0,
        "a regenerate with nothing upstream changed swept Setup1's cuts through the turn {deg:?} again ({took:?} for two)"
    );
}

#[test]
fn a_side_on_carry_is_read_from_the_cache_on_a_regenerate() {
    regenerate_reads_the_cache([-90.0, 0.0, 0.0]);
}

#[test]
fn a_two_axis_turn_carry_is_read_from_the_cache_on_a_regenerate() {
    regenerate_reads_the_cache([-90.0, 0.0, 90.0]);
}

#[test]
fn a_flip_carry_is_read_from_the_cache_on_a_regenerate() {
    regenerate_reads_the_cache([180.0, 0.0, 0.0]);
}
