//! A refused public load leaves the caller's world unchanged (#7822).
//!
//! `open_noted` on a world that already holds a document must return the
//! error and that same document. The check below is the workholding
//! refusal that used to run after `units::set`.
//!
//! Gate map (M4.4): covers app::project::apply, app::project::wire.

use camcraft_app::model;
use camcraft_app::project;
use camcraft_app::units::{self, Unit};
use camcraft_app::world::new_world;

#[test]
fn a_refused_load_keeps_the_callers_world() {
    let world = new_world();
    units::set(&world, Unit::Inches);
    let _kept = model::spawn(&world, "Keep");
    let before = project::save_text(&world).expect("snapshot of the populated world");
    let mut incoming: serde_json::Value = serde_json::from_str(&before).expect("project JSON");
    incoming["units"] = serde_json::json!("mm");
    incoming["entities"] = serde_json::json!([{
        "name": "BrokenSetup",
        "translation": [0.0, 0.0, 0.0],
        "kind": "setup",
        "setup": {"stock": "Stock", "wcs": "WCS", "workholding_max_rpm": -1.0}
    }]);
    let text = serde_json::to_string(&incoming).expect("incoming text");

    let error = project::open_noted(&world, &text).expect_err("invalid workholding rpm");
    assert!(error.to_string().contains("BrokenSetup"), "{error}");
    assert_eq!(
        units::of(&world),
        Unit::Inches,
        "a refused load leaves the target world's units"
    );
    assert_eq!(
        project::save_text(&world).expect("document after refusal"),
        before,
        "a refused load leaves every singleton and entity"
    );
}
