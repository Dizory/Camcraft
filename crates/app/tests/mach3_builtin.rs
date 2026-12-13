//! Integration tests for Mach3 built-in registry entry (#3530, #2482).
//!
//! Gate map (M4.4): covers app::posting (BUILTINS, post_serves, post_setup)
//! with assets/posts/mach3.cps.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, SetSetupMachine, SetSetupPost, SetStock,
};
use camcraft_app::machine::{parse_mch, Kind};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

#[test]
fn mach3_is_registered_and_serves_mills_and_mill_turns_only() {
    assert!(
        posting::BUILTINS.iter().any(|(name, _)| *name == "Mach3"),
        "Mach3 must be registered in posting::BUILTINS"
    );
    assert!(posting::post_serves("Mach3", Kind::Mill));
    assert!(posting::post_serves("Mach3", Kind::MillTurn));
    for kind in [Kind::Lathe, Kind::Plasma, Kind::WireEdm, Kind::SinkerEdm, Kind::Waterjet] {
        assert!(!posting::post_serves("Mach3", kind), "Mach3 must not serve {kind:?}");
    }
}

#[test]
fn mach3_declares_explains_paren_and_posts_full_app_setup_cleanly() {
    let cps = posting::builtin_post_text("Mach3").expect("Mach3 built-in");
    assert!(cps.contains("explains = \"paren\""), "Mach3 must declare explains = \"paren\"");

    let world = new_world();
    let mut history = History::default();
    history.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));

    let vmc_json = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/3axis-vmc.mch"),
    )
    .expect("3axis-vmc.mch reads");
    let vmc = parse_mch(&vmc_json).expect("3axis-vmc parses");
    history.execute(
        &world,
        SetSetupMachine::new(&world, "Setup1", Some(("3axis-vmc.mch".into(), Some(vmc)))).expect("valid"),
    );

    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default())
        .expect("stock");
    history.execute(&world, stock);

    let tool_name = "EM-0600-4FL";
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == tool_name)
        .map(|(_, t)| t)
        .expect("catalog tool");
    history.execute(&world, AddTool::new(&world, tool_name, tool).expect("add tool"));

    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    history.execute(&world, CreateOperation::new(&world, "Face1", tool_name, SrcRef::Stock, params).expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    history.execute(
        &world,
        SetSetupPost::new(&world, "Setup1", Some(PostRef::Named("Mach3".into()))).expect("set post"),
    );

    let dir = std::env::temp_dir().join(format!("camcraft-3530-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let nc = dir.join("prog.nc");
    posting::post_setup(&world, &nc).expect("Mach3 posts cleanly");
    let text = std::fs::read_to_string(&nc).expect("read nc");
    assert!(text.contains("M30"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
