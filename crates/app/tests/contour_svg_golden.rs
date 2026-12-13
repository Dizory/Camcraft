//! #3042: SVG profile: pin a posted 2D Contour golden (`linuxcnc.cps`).
//!
//! Provenance: our own SVG plate-with-hole fixture over `ImportSvg`,
//! `CreateOperation`, `GenerateOperation`, and `posting::post`.

use std::path::PathBuf;

use camcraft_app::commands::{
    AddTool, Command, CommandError, CreateOperation, DxfOptions, GenerateOperation, History,
    ImportSvg, SetStock,
};
use camcraft_app::machining2d::Lead;
use camcraft_app::operation::{self, Height, HeightReference, OpParams, OpType, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn run<C: Command + 'static>(world: &World, h: &mut History, r: Result<C, CommandError>, what: &str) {
    let cmd = r.unwrap_or_else(|e| panic!("{what} build: {e:?}"));
    h.execute(world, cmd);
}

#[test]
fn svg_plate_with_hole_contour_posts_golden_linuxcnc_program() {
    let dir = std::env::temp_dir().join(format!("camcraft-3042-svg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let svg_path = dir.join("plate_with_hole.svg");
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="80mm" viewBox="0 0 100 80">
  <rect x="0" y="0" width="100" height="80"/>
  <circle cx="50" cy="40" r="10"/>
</svg>"#;
    std::fs::write(&svg_path, svg).expect("write svg");

    let world = new_world();
    let mut history = History::default();
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .map(|(_, t)| t)
        .expect("EM-0400-2FL");
    run(&world, &mut history, AddTool::new(&world, "EM-0400-2FL", tool), "add tool");
    run(
        &world,
        &mut history,
        SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 80.0, dz: 10.0 }, Location::default()),
        "set stock",
    );
    run(
        &world,
        &mut history,
        ImportSvg::new(&world, None, &svg_path, &DxfOptions::default()),
        "import svg",
    );

    let mut params = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour {
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        stepdown,
        lead,
        tolerance,
        ..
    } = &mut params
    {
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
        *retract_z = Height::of(HeightReference::TopOfStock, 5.0);
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::of(HeightReference::TopOfStock, -2.0);
        *stepdown = 2.0;
        *lead = Lead::None;
        *tolerance = 0.005;
    }
    run(
        &world,
        &mut history,
        CreateOperation::new(
            &world,
            "SvgContour",
            "EM-0400-2FL",
            SrcRef::Entity("plate_with_hole".into()),
            params,
        ),
        "create contour",
    );
    run(&world, &mut history, GenerateOperation::new(&world, "SvgContour"), "generate contour");

    let nc_path = dir.join("plate_with_hole.nc");
    let posted = posting::post_setup(&world, &nc_path).expect("post linuxcnc");
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/contour_svg_plate.nc");
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&golden, &posted.program).expect("write golden");
    }
    let committed = std::fs::read_to_string(&golden).expect("read golden");
    assert_eq!(posted.program, committed, "SVG contour golden mismatch");
    let _ = std::fs::remove_dir_all(&dir);
}
