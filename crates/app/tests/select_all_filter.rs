//! #7693 review: the Select-all filter answers what a command build answers,
//! pick for pick - on a part turned in its setup, and on a pick that lands on
//! a "Do not touch" item. The filter narrows a refused whole set with one
//! accept test per candidate instead of one command build per pick, so every
//! test here reads the filter's verdict beside a real build's for the same
//! candidate: the two must agree, and the pin fails the moment the mirror
//! drifts from the law it mirrors.
//!
//! Provenance: our own tests over our own commands and pick doors; no vendor
//! material consulted.
//!
//! Gate map (#7693): covers app::commands::operation::geometry (PickFilter,
//! pickable_of), app::operation::picks (face_door), app::operation::avoid
//! (overlap_issue), app::operation::selection (route_picks' pose read).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, History, ImportModel,
    SetOperationDoNotTouch, SetOperationGeometry, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{
    Carried, DoNotTouch, FeatureSel, GeoSel, Height, KindInfo, OpParams, OpType, SrcRef,
};
use camcraft_app::pick::{self, PickKinds};
use camcraft_app::schema::Location;
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0400-2FL";
const TOP: f64 = 10.0;

/// Two triangles over the quad `a b c d`.
fn quad(t: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3) {
    t.push(Triangle::new(a, b, c));
    t.push(Triangle::new(a, c, d));
}

/// A grid of `n` x `n` open pockets, each one floor and four walls: five
/// faces per pocket, all axis-aligned, so a face is level or plumb and no
/// candidate sits near a door's tolerance.
fn grid(n: usize) -> Vec<Triangle> {
    let (side, pitch) = (10.0, 20.0);
    let mut t = Vec::new();
    for iy in 0..n {
        for ix in 0..n {
            let (x0, y0) = (ix as f64 * pitch, iy as f64 * pitch);
            let (x1, y1) = (x0 + side, y0 + side);
            let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
            // The floor, facing up.
            quad(&mut t, p(x0, y0, 0.0), p(x1, y0, 0.0), p(x1, y1, 0.0), p(x0, y1, 0.0));
            // Four walls, each facing into the pocket.
            quad(&mut t, p(x0, y0, 0.0), p(x0, y0, TOP), p(x1, y0, TOP), p(x1, y0, 0.0));
            quad(&mut t, p(x1, y0, 0.0), p(x1, y0, TOP), p(x1, y1, TOP), p(x1, y1, 0.0));
            quad(&mut t, p(x1, y1, 0.0), p(x1, y1, TOP), p(x0, y1, TOP), p(x0, y1, 0.0));
            quad(&mut t, p(x0, y1, 0.0), p(x0, y1, TOP), p(x0, y0, TOP), p(x0, y0, 0.0));
        }
    }
    t
}

/// One operation's parameters, seeded the way the ribbon seeds a new op, with
/// heights that read no selection: the first-offender refusals this file
/// compares are the pick door's and the "Do not touch" door's, not a height's.
fn params_of(kind: OpType) -> OpParams {
    let carried = Carried {
        feed: 1000.0,
        plunge: 300.0,
        climb: true,
        clearance: Height::fixed(40.0),
        stepover: 2.5,
        stepdown: 2.0,
        top: Height::fixed(TOP),
        bottom: Height::fixed(0.0),
        retract: Height::fixed(30.0),
        tilt: None,
    };
    let row = KindInfo::ALL.iter().find(|r| r.ty == kind).expect("a catalog row");
    (row.seed)(&carried)
}

/// The seeded document plus the pocket grid, with `kind`'s operation on the
/// grid's first floor and no "Do not touch" set.
fn grid_doc(n: usize, kind: OpType) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("grid", Mesh::from_facets(grid(n))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, at).expect("stock"),
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    let floor = floors(&world).into_iter().next().expect("a floor to open the operation on");
    let op = CreateOperation::new(&world, "Grid1", TOOL, SrcRef::Selection(vec![floor]), params_of(kind));
    h.execute(&world, op.expect("create the grid operation"));
    (world, h)
}

/// Every face a Faces-mode press is offered, in the press's own order.
fn candidates(world: &World) -> Vec<GeoSel> {
    pick::all_pickable(world, PickKinds::FACES, |_| false)
}

/// A picked face's unit normal as the model holds it, before the body's pose
/// turns it.
fn model_normal(world: &World, g: &GeoSel) -> [f64; 3] {
    let entity = model::find_by_name(world, &g.entity).expect("the pick's body");
    let features = model::features_of(world, &entity).expect("the body's features");
    let id = match &g.feature {
        FeatureSel::Face(id) => *id,
        _ => panic!("{} is not a face pick", g.feature),
    };
    features.faces.iter().find(|f| f.id == id).expect("the picked face").normal
}

/// The grid's floors: level in the model frame, facing up.
fn floors(world: &World) -> Vec<GeoSel> {
    candidates(world)
        .into_iter()
        .filter(|g| model_normal(world, g)[2] > 1.0 - 1e-6)
        .collect()
}

/// The filter's verdict for every candidate, each one checked against a real
/// `SetOperationGeometry` build of that single pick - the very build the
/// freeze fix replaced. Returns the pairs so a test can say more about them.
fn verdicts(world: &World, name: &str) -> Vec<(GeoSel, bool)> {
    let filter = SetOperationGeometry::pick_filter(world, name).expect("a filter for a pick operation");
    let all = candidates(world);
    assert!(all.len() >= 20, "the grid offers every face: {} candidates", all.len());
    let mut out = Vec::with_capacity(all.len());
    for g in all {
        let refused = match SetOperationGeometry::new(world, name, vec![g.clone()]) {
            Ok(_) => None,
            Err(e) => Some(e.to_string()),
        };
        let accepted = filter.accepts(world, &g);
        assert_eq!(
            accepted,
            refused.is_none(),
            "the filter and a build disagree about {} {}: filter says {accepted}, the build says {:?}",
            g.entity,
            g.feature,
            refused
        );
        out.push((g, accepted));
    }
    assert!(out.iter().any(|(_, kept)| *kept), "the pin keeps something of {} picks", out.len());
    assert!(out.iter().any(|(_, kept)| !*kept), "the pin drops something of {} picks", out.len());
    out
}

/// The commit that fixed the turned-part blocker: the door is asked in the
/// SETUP frame, so the filter and the build agree pick for pick - before the
/// fix the filter kept the faces level as modelled, the build kept the faces
/// level as set up, and the one queued command refused the whole list.
#[test]
fn a_turned_body_keeps_the_verdict_a_build_gives_each_pick() {
    for kind in [OpType::Pocket, OpType::Face] {
        let (world, mut h) = grid_doc(3, kind);
        // The plain part: a face level as modelled is level as set up, which
        // is the case the filter always got right.
        verdicts(&world, "Grid1");
        let turn = AlignPartToSetup::turn(&world, "Setup1", [-90.0, 0.0, 0.0], TurnPivot::PartCentre);
        h.execute(&world, turn.expect("turn the part a quarter turn about X"));
        let kept: Vec<GeoSel> = verdicts(&world, "Grid1")
            .into_iter()
            .filter(|(_, accepted)| *accepted)
            .map(|(g, _)| g)
            .collect();
        // A quarter turn about X stands the grid on its side: the faces the
        // door takes are the model's Y walls, and every floor the model holds
        // is plumb in the setup and refused. Read in the model frame the
        // answer would be exactly the other way round.
        assert!(
            kept.iter().all(|g| model_normal(&world, *g)[2].abs() < 1e-6),
            "{kind}: no face level as modelled survives a quarter turn about X"
        );
        assert!(
            kept.iter().any(|g| model_normal(&world, *g)[1].abs() > 1.0 - 1e-6),
            "{kind}: the faces level in the setup are the model's Y walls"
        );
    }
}

/// The second blocker: a pick that lands on a "Do not touch" item is dropped
/// by the filter through the build's own overlap check, so a select-all can
/// keep the rest of the part instead of queueing a set the command refuses.
#[test]
fn a_do_not_touch_pick_is_dropped_by_the_filter_as_a_build_drops_it() {
    let (world, mut h) = grid_doc(2, OpType::Pocket);
    let floors = floors(&world);
    assert!(floors.len() >= 4, "the grid is two by two: {} floors", floors.len());
    let protected = floors.get(1).cloned().expect("a second floor to protect");
    let dnt = DoNotTouch { clearance: 0.0, picks: vec![protected.clone()] };
    h.execute(&world, SetOperationDoNotTouch::new(&world, "Grid1", dnt).expect("protect a floor"));

    let pairs = verdicts(&world, "Grid1");
    let kept = pairs
        .iter()
        .find(|(g, _)| *g == protected)
        .map(|(_, accepted)| *accepted)
        .expect("the protected pick is one of the candidates");
    assert!(!kept, "a pick on a 'Do not touch' item is dropped by the filter");
    let why = match SetOperationGeometry::new(&world, "Grid1", vec![protected.clone()]) {
        Ok(_) => panic!("a protected pick must be refused by the build"),
        Err(e) => e.to_string(),
    };
    assert!(why.contains("Do not touch"), "and the build says so by name: {why}");
    // The floors the operation does not protect are untouched by it.
    for floor in floors.iter().filter(|f| **f != protected) {
        assert!(
            pairs.iter().any(|(g, accepted)| g == floor && *accepted),
            "{} stays selectable: the protection is one face",
            floor.feature
        );
    }
}
