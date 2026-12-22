//! #8152: a staged finish Face after a rough Face reads the stock under its
//! tool's swept disc. Raw stock beyond that disc (by more than the stock
//! grid's cell) does not refuse it; a Face of the stock reads the stock that
//! the rough left. A finish whose tool does meet raw stock over its Top Z is
//! still refused.
//!
//! The sizes are those of the report: box stock 101.6 x 63.5 x 25.4 mm,
//! model top 1.397 mm under the stock top, a 10 mm end mill.
//!
//! Provenance: our own fixtures; the depth-of-cut ladder is general
//! machining knowledge.
//!
//! Gate map (#8152): covers app::operation (generate, top_stock::face_top),
//! motion::machining2d (face_stage).

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const STOCK_TOP: f64 = 25.4;
const MODEL_TOP: f64 = 25.4 - 1.397;
const LEAVE: f64 = 0.127;

fn face(top: Option<f64>, cut: f64, floor_stock: f64, step: f64) -> OpParams {
    OpParams::Face {
        floor_stock,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(40.0),
        cut_z: Height::fixed(cut),
        top_z: top.map(Height::fixed),
        stepdown: Some(step),
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A rough Face of `rough_src` (Top Z the stock top, Cut Z the model top,
/// 0.127 mm floor stock, 1.3 mm stepdown), then a finish Face of
/// `finish_src` (Top Z on the rough floor, Cut Z the model top, 0.2 mm
/// stepdown). A 90 x 50 mm model `part` under the stock, and the model
/// `other` of half sizes `(hx, hy)` when given. Gives the finish's feed
/// Zs, highest first, or its refusal.
fn finish(rough_src: SrcRef, finish_src: SrcRef, other: Option<(&str, f64, f64)>) -> Result<Vec<f64>, String> {
    let world = new_world();
    let mut h = History::default();
    let part = camcraft_app::geometry::cube(Point3::new(-45.0, -25.0, 0.0), Point3::new(45.0, 25.0, MODEL_TOP));
    h.execute(&world, ImportModel::from_mesh("part", part));
    if let Some((name, hx, hy)) = other {
        let m = camcraft_app::geometry::cube(Point3::new(-hx, -hy, 0.0), Point3::new(hx, hy, MODEL_TOP));
        h.execute(&world, ImportModel::from_mesh(name, m));
    }
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 101.6, dy: 63.5, dz: STOCK_TOP }, Location::default()).expect("stock"));
    let mill = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, "Mill", mill).expect("tool"));
    let rough = face(Some(STOCK_TOP), MODEL_TOP, LEAVE, 1.3);
    let fin = face(Some(MODEL_TOP + LEAVE), MODEL_TOP, 0.0, 0.2);
    h.execute(&world, CreateOperation::new(&world, "Rough", "Mill", rough_src, rough).expect("rough"));
    h.execute(&world, CreateOperation::new(&world, "Finish", "Mill", finish_src, fin).expect("finish"));
    h.execute(&world, GenerateOperation::new(&world, "Rough").expect("generate rough"));
    let r = model::find_by_name(&world, "Rough").expect("rough op");
    if let Some(f) = operation::failure_of(&world, &r) {
        return Err(format!("the rough failed: {}", f.message));
    }
    // A refused generation is refused when the command is made.
    h.execute(&world, GenerateOperation::new(&world, "Finish").map_err(|e| format!("{e:?}"))?);
    let e = model::find_by_name(&world, "Finish").expect("finish op");
    if let Some(f) = operation::failure_of(&world, &e) {
        return Err(f.message);
    }
    let t = model::toolpath_of(&world, &e).ok_or("no finish path")?.path;
    let mut zs: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    Ok(zs)
}

fn one_level_at_cut_z(zs: &Result<Vec<f64>, String>) {
    let zs = zs.as_ref().expect("the finish generates");
    assert!(zs.first().is_some_and(|&z| z <= MODEL_TOP + 1e-6), "no feed over Cut Z: {zs:?}");
    assert!(zs.last().is_some_and(|&z| (z - MODEL_TOP).abs() < 1e-6), "the level is at Cut Z: {zs:?}");
}

/// The rough faced a 94 x 58 mm model round the part, so the raw stock
/// stands from 4 mm beyond the finish's reach in Y. Read over the box of
/// the path grown by more than a tool radius, that stock refused the finish.
#[test]
fn a_finish_face_reads_no_raw_stock_beyond_its_tool() {
    one_level_at_cut_z(&finish(SrcRef::Entity("wide".into()), SrcRef::Entity("part".into()), Some(("wide", 47.0, 29.0))));
}

#[test]
fn a_finish_face_of_the_stock_reads_the_stock_the_rough_left() {
    one_level_at_cut_z(&finish(SrcRef::Stock, SrcRef::Stock, None));
}

#[test]
fn a_finish_face_whose_tool_meets_raw_stock_over_top_z_is_still_refused() {
    // The rough faced only a 20 x 20 patch: the finish of the whole part
    // meets the raw stock top, 1.27 mm over its Top Z with a 0.2 mm stepdown.
    let out = finish(SrcRef::Entity("patch".into()), SrcRef::Entity("part".into()), Some(("patch", 10.0, 10.0)));
    let msg = out.expect_err("the finish meets raw stock: it must refuse");
    assert!(msg.contains("exceeds the first stepdown"), "{msg}");
}
