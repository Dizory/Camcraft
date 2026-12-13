//! #2055: Protection commands, generation and the post gate.
//! Gate map (M4.4): covers app::operation, app::commands::operation::do_not_touch,
//! app::mcp, app::posting, motion::machining2d::pocket, motion::machining2d::contour_avoid,
//! motion::machining3d, sim::verify::avoid, sim::verify::avoid_approach.

mod common;
mod do_not_touch_support;
#[path = "do_not_touch/contour.rs"]
mod contour;
#[path = "do_not_touch/trace.rs"]
mod trace;
#[path = "do_not_touch/approach.rs"]
mod approach;
#[path = "do_not_touch/approach_tilted.rs"]
mod approach_tilted;

use camcraft_app::commands::SetOperationDoNotTouch;
use camcraft_app::verify::{FixturePart, Warning};
use camcraft_app::world::new_world;
use camcraft_app::{model, operation, posting, project};
use do_not_touch_support::setup_plate_and_tower;
use serde_json::json;

/// Extract active G90 `(x, y, z)` motion waypoints from Fanuc NC text (skipping G28/G53 home lines).
fn nc_waypoints(nc: &str) -> Vec<[f64; 3]> {
    let (mut x, mut y, mut z) = (0.0, 0.0, 50.0);
    let mut armed = false;
    let mut pts = Vec::new();
    for line in nc.lines() {
        let trim = line.trim();
        if trim.contains("G43") || trim.contains("G54") {
            armed = true;
            continue;
        }
        if !armed || trim.contains("G28") || trim.contains("G53") || trim.contains("G91") || trim.starts_with('(') {
            continue;
        }
        let mut saw_coord = false;
        for tok in trim.split_whitespace() {
            if let Some(rest) = tok.strip_prefix('X')
                && let Ok(v) = rest.parse::<f64>()
            {
                x = v;
                saw_coord = true;
            } else if let Some(rest) = tok.strip_prefix('Y')
                && let Ok(v) = rest.parse::<f64>()
            {
                y = v;
                saw_coord = true;
            } else if let Some(rest) = tok.strip_prefix('Z')
                && let Ok(v) = rest.parse::<f64>()
            {
                z = v;
                saw_coord = true;
            }
        }
        if saw_coord {
            pts.push([x, y, z]);
        }
    }
    pts
}

#[test]
fn offset2d_do_not_touch_keeps_full_tool_clear_of_protected_face_and_edge() {
    let (dir, mut c, plate_top, tower_top_face, tower_edge, tower_vert) = setup_plate_and_tower("offset2d");
    let added = c.ok("add_operation", json!({
        "kind": "2D Offset",
        "tool": "SteppedMill",
        "params": {
            "stepover": 2.5,
            "stepdown": 7.0,
            "stock_to_leave": 0.5,
            "top_z": { "reference": "fixed", "offset": 24.0 },
            "bottom_z": { "reference": "fixed", "offset": 10.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 },
            "retract_z": { "reference": "fixed", "offset": 26.0 }
        }
    }));
    let op_name = added["operation"].as_str().expect("op name").to_owned();
    c.ok("set_operation_geometry", json!({
        "operation": op_name,
        "picks": [{ "model": "plate", "id": plate_top }]
    }));

    // Baseline WITHOUT Do not touch enters right through the center tower box [-6..6].
    c.ok("generate", json!({ "name": op_name }));
    let base_nc = dir.join("baseline.nc");
    let base_err = c.refused("post", json!({ "output": base_nc.display().to_string(), "post": "Fanuc" }));
    assert!(
        base_err.contains("gouge") && base_err.contains("10.00"),
        "unprotected baseline must cut into tower at z=10: {base_err}"
    );

    // Protect tower top face + an edge chain with 1.5 mm clearance (plus 0.5 mm stock_to_leave = 2.0 mm).
    let vertex_err = c.refused("set_operation_do_not_touch", json!({
        "operation": op_name,
        "picks": [{ "model": "tower", "id": tower_vert }]
    }));
    assert!(vertex_err.contains("vertex"), "expected vertex refusal: {vertex_err}");
    let neg_err = c.refused("set_operation_do_not_touch", json!({
        "operation": op_name,
        "clearance": -0.5,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    assert!(neg_err.contains("finite"), "expected negative clearance refusal: {neg_err}");

    c.ok("set_operation_do_not_touch", json!({
        "operation": op_name,
        "clearance": 1.5,
        "picks": [
            { "model": "tower", "id": tower_top_face },
            { "model": "tower", "id": tower_edge }
        ]
    }));

    let got = c.ok("get_operation_do_not_touch", json!({ "operation": op_name }));
    assert_eq!(got["clearance"], json!(1.5));
    assert_eq!(got["picks"].as_array().map(Vec::len), Some(2));

    let generated = c.ok("generate", json!({ "name": op_name }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = c.ok("verify", json!({}));
    assert_eq!(ver["ok"], json!(true), "{ver}");
    let nc = dir.join("offset.nc");
    let posted = c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert!(posted["lines"].as_u64().is_some_and(|n| n > 0));
    let prot_txt = std::fs::read_to_string(&nc).expect("read protected nc");
    let prot_pts = nc_waypoints(&prot_txt);
    // At cut depth z=10, flute r=3 + req 2.0 = 5.0 outside [-6, 6] => at least outside (-10.9, 10.9).
    for p in prot_pts.iter().filter(|p| p[2] < 24.0 - 1e-3) {
        let dx = (p[0].abs() - 6.0).max(0.0);
        let dy = (p[1].abs() - 6.0).max(0.0);
        let dist = dx.hypot(dy);
        assert!(
            dist >= 5.0 - 1e-2,
            "cut waypoint {p:?} came closer ({dist:.3} mm) than 5.0 mm to tower [-6..6]"
        );
    }

    // Tilted (3+2) Offset2D with Do not touch also generates & verifies clean.
    let tilted = c.ok("add_operation", json!({
        "kind": "2D Offset",
        "tool": "SteppedMill",
        "source": "plate",
        "params": {
            "stepover": 2.5,
            "stepdown": 13.0,
            "top_z": { "reference": "fixed", "offset": 28.0 },
            "bottom_z": { "reference": "fixed", "offset": 15.0 },
            "clearance_z": { "reference": "fixed", "offset": 45.0 },
            "retract_z": { "reference": "fixed", "offset": 35.0 },
            "tilt": { "a_deg": 5.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] }
        }
    }))["operation"].as_str().expect("tilted op").to_owned();
    c.ok("set_operation_do_not_touch", json!({
        "operation": tilted,
        "clearance": 1.0,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    let tgen = c.ok("generate", json!({ "name": tilted }));
    assert_eq!(tgen["generated"][0]["status"], json!("ok"), "{tgen}");
    let tver = c.ok("verify", json!({ "name": tilted }));
    assert_eq!(tver["ok"], json!(true), "{tver}");
    assert!(
        !tver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| f["kind"] == json!("avoid_hit"))),
        "tilted op must have zero avoid_hit findings: {tver}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pocket3d_do_not_touch_keeps_clear_raises_links_and_blocks_impossible_cut() {
    let (dir, mut c, plate_top, tower_top_face, _tower_edge, _vert) = setup_plate_and_tower("pocket3d");
    let added = c.ok("add_operation", json!({
        "kind": "3D Pocket",
        "tool": "SteppedMill",
        "source": "plate",
        "params": {
            "stepover": 2.8,
            "stepdown": 6.0,
            "stock_to_leave": 0.5,
            "top_z": { "reference": "fixed", "offset": 24.0 },
            "bottom_z": { "reference": "fixed", "offset": 12.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 },
            "retract_z": { "reference": "fixed", "offset": 26.0 }
        }
    }));
    let op_name = added["operation"].as_str().expect("op name").to_owned();
    c.ok("set_operation_do_not_touch", json!({
        "operation": op_name,
        "clearance": 1.0,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    let got = c.ok("get_operation_do_not_touch", json!({ "operation": op_name }));
    assert_eq!(got["picks"].as_array().map(Vec::len), Some(1));
    let geom = c.ok("get_operation_geometry", json!({ "operation": op_name }));
    assert_eq!(geom["do_not_touch"]["clearance"], json!(1.0));
    assert_eq!(geom["do_not_touch"]["picks"].as_array().map(Vec::len), Some(1));

    // Check Waterline, OffsetRings+shell, Adaptive, rest_rough+feed_opt, KeepDown.
    for (patch, label) in [
        (json!({ "strategy": "waterline", "entry": "plunge" }), "waterline"),
        (json!({ "strategy": "offset_rings", "entry": "ramp", "shell": true }), "offset_rings+shell"),
        (json!({ "strategy": "waterline", "entry": "helix", "rest_rough": true, "feed_opt": true }), "rest+feed_opt"),
        (json!({ "strategy": "adaptive", "entry": "helix", "shell": false, "rest_rough": false, "feed_opt": false }), "adaptive"),
    ] {
        c.ok("edit_operation", json!({ "name": op_name, "params": patch }));
        let generated = c.ok("generate", json!({ "name": op_name }));
        assert_eq!(generated["generated"][0]["status"], json!("ok"), "{label}: {generated}");
        let ver = c.ok("verify", json!({ "name": op_name }));
        assert_eq!(ver["ok"], json!(true), "{label}: {ver}");
    }

    // Undo/redo around SetOperationDoNotTouch + GenerateOperation.
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    c.ok("set_operation_do_not_touch", json!({
        "operation": op_name,
        "clearance": 2.0,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    c.ok("undo", json!({}));
    let after_undo = c.ok("get_operation_do_not_touch", json!({ "operation": op_name }));
    assert_eq!(after_undo["clearance"], json!(1.0));
    c.ok("redo", json!({}));
    assert_eq!(c.ok("get_operation_do_not_touch", json!({ "operation": op_name }))["clearance"], json!(2.0));

    // Unsupported kind refusal + overlap with src & Include boundary refusal.
    // #3344: 2D Contour takes protection now; a Slot does not.
    let slot_op = c.ok("add_operation", json!({ "kind": "Slot", "tool": "SteppedMill" }))["operation"]
        .as_str()
        .expect("slot name")
        .to_owned();
    let unsup = c.refused("set_operation_do_not_touch", json!({
        "operation": slot_op,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    assert!(
        unsup.contains("2D Contour")
            && unsup.contains("2D Pocket")
            && unsup.contains("2D Offset")
            && unsup.contains("3D Pocket")
            && unsup.contains("Engrave"),
        "unsupported msg: {unsup}"
    );

    let op2 = c.ok("add_operation", json!({ "kind": "2D Offset", "tool": "SteppedMill" }))["operation"]
        .as_str()
        .expect("op2 name")
        .to_owned();
    c.ok("set_operation_geometry", json!({
        "operation": op2,
        "picks": [{ "model": "plate", "id": plate_top }]
    }));
    let msg = c.refused("set_operation_do_not_touch", json!({
        "operation": op2,
        "picks": [{ "model": "plate", "id": plate_top }]
    }));
    assert!(msg.contains("plate"), "refusal must name item: {msg}");

    // Protect tower on op2, then try adding tower_top_face into op2's Include boundary -> refused!
    c.ok("set_operation_do_not_touch", json!({
        "operation": op2,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    let area_overlap = c.refused("set_operation_area", json!({
        "operation": op2,
        "area": {
            "extra": [{ "mode": "include", "picks": [{ "model": "tower", "id": tower_top_face }] }]
        }
    }));
    assert!(area_overlap.contains("tower"), "expected Include overlap refusal: {area_overlap}");
    let geom_overlap = c.refused("set_operation_geometry", json!({
        "operation": op2,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    assert!(geom_overlap.contains("tower"), "expected SetOperationGeometry overlap refusal: {geom_overlap}");

    // Covering the entire plate with a protected face refuses generation naming the protected item.
    let op3 = c.ok("add_operation", json!({
        "kind": "2D Offset",
        "tool": "SteppedMill",
        "source": "plate",
        "params": {
            "stepover": 2.5,
            "stepdown": 5.0,
            "top_z": { "reference": "fixed", "offset": 24.0 },
            "bottom_z": { "reference": "fixed", "offset": 12.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 },
            "retract_z": { "reference": "fixed", "offset": 26.0 }
        }
    }))["operation"].as_str().expect("op3 name").to_owned();
    c.ok("set_operation_do_not_touch", json!({
        "operation": op3,
        "clearance": 16.0,
        "picks": [{ "model": "plate", "id": plate_top }]
    }));
    let blocked = c.refused("generate", json!({ "name": op3 }));
    assert!(blocked.contains("plate") && blocked.contains("Do not touch"), "expected item name in refusal: {blocked}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn do_not_touch_post_gate_blocks_violations() {
    let (dir, mut c, plate_top, tower_top_face, tower_edge, _vert) = setup_plate_and_tower("proj_gate");
    let op_name = c.ok("add_operation", json!({
        "kind": "2D Offset",
        "tool": "SteppedMill",
        "params": {
            "stepover": 2.5,
            "stepdown": 7.0,
            "stock_to_leave": 0.5,
            "top_z": { "reference": "fixed", "offset": 24.0 },
            "bottom_z": { "reference": "fixed", "offset": 10.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 },
            "retract_z": { "reference": "fixed", "offset": 26.0 }
        }
    }))["operation"].as_str().expect("op name").to_owned();
    c.ok("set_operation_geometry", json!({
        "operation": op_name,
        "picks": [{ "model": "plate", "id": plate_top }]
    }));
    c.ok("set_operation_do_not_touch", json!({
        "operation": op_name,
        "clearance": 1.5,
        "picks": [
            { "model": "tower", "id": tower_top_face },
            { "model": "tower", "id": tower_edge }
        ]
    }));
    c.ok("generate", json!({ "name": op_name }));

    let proj_path = dir.join("protected.camproj");
    c.ok("save_project", json!({ "path": proj_path.display().to_string() }));

    // Moving the protected tower into the cut path stales the op AND is caught by live_avoid_problems,
    // blocking both verify and post without writing NC output.
    c.ok("move_model", json!({ "name": "tower", "position": [22.0, 0.0, 0.0] }));
    let ver_bad = c.ok("verify", json!({}));
    assert_eq!(ver_bad["ok"], json!(false), "{ver_bad}");
    let post_bad = dir.join("blocked.nc");
    let refused = c.refused("post", json!({ "output": post_bad.display().to_string(), "post": "Fanuc" }));
    assert!(!post_bad.exists(), "blocked post must never write NC output: {refused}");

    // Also test a freshly loaded world where a cached toolpath carries a Do not touch violation:
    // both live_avoid_problems and Warning::AvoidHit block posting via verification_report + post_to_file.
    let w = new_world();
    project::load(&w, &proj_path).expect("reload saved project");
    let live_problems = operation::avoid::live_avoid_problems(&w);
    assert!(live_problems.is_empty(), "loaded clean project has no live avoid problems: {live_problems:?}");
    let op_ent = model::find_by_name(&w, &op_name).expect("op entity");
    let mut cache = model::toolpath_of(&w, &op_ent).expect("cached toolpath");
    cache.warnings.push(Warning::AvoidHit { at: 0, item: 1, part: FixturePart::Holder, short_mm: 0.4 });
    op_ent.entity_view(&w).set(cache);
    let gate = posting::verification_report(&w);
    assert!(gate.problems.is_empty(), "clean problems before move: {gate:?}");
    let err = posting::post_setup(&w, &post_bad)
        .expect_err("cached AvoidHit must block post");
    assert!(err.contains("Do not touch") || err.contains("warning"), "expected block message: {err}");
    assert!(!post_bad.exists(), "blocked post must never create NC output");

    // Clean API checks.
    assert!(Warning::AvoidHit { at: 0, item: 1, part: FixturePart::Holder, short_mm: 0.4 }.blocks_post());
    let _ = std::any::type_name::<SetOperationDoNotTouch>();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pocket2d_do_not_touch_keeps_full_tool_clear_of_protected_face_and_edge() {
    let (dir, mut c, plate_top, tower_top_face, tower_edge, _vert) = setup_plate_and_tower("pocket2d");
    let added = c.ok("add_operation", json!({
        "kind": "2D Pocket",
        "tool": "SteppedMill",
        "params": {
            "stepover": 2.5,
            "stepdown": 7.0,
            "stock_to_leave": 0.5,
            "strategy": "waterline",
            "entry": "helix",
            "helix_radius": 1.5,
            "top_z": { "reference": "fixed", "offset": 24.0 },
            "bottom_z": { "reference": "fixed", "offset": 10.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 },
            "retract_z": { "reference": "fixed", "offset": 26.0 }
        }
    }));
    let op_name = added["operation"].as_str().expect("op name").to_owned();
    c.ok("set_operation_geometry", json!({
        "operation": op_name,
        "picks": [{ "model": "plate", "id": plate_top }]
    }));

    // Baseline WITHOUT Do not touch cuts right through the center tower box [-6..6].
    c.ok("generate", json!({ "name": op_name }));
    let base_nc = dir.join("baseline.nc");
    let base_err = c.refused("post", json!({ "output": base_nc.display().to_string(), "post": "Fanuc" }));
    assert!(
        base_err.contains("gouge") && base_err.contains("10.00"),
        "unprotected baseline must cut into tower at z=10: {base_err}"
    );

    // Protect tower top face + an edge chain with 1.5 mm clearance (plus 0.5 mm stock_to_leave = 2.0 mm).
    c.ok("set_operation_do_not_touch", json!({
        "operation": op_name,
        "clearance": 1.5,
        "picks": [
            { "model": "tower", "id": tower_top_face },
            { "model": "tower", "id": tower_edge }
        ]
    }));

    let generated = c.ok("generate", json!({ "name": op_name }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = c.ok("verify", json!({}));
    assert_eq!(ver["ok"], json!(true), "{ver}");
    let nc = dir.join("pocket2d.nc");
    let posted = c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert!(posted["lines"].as_u64().is_some_and(|n| n > 0));
    let prot_txt = std::fs::read_to_string(&nc).expect("read protected nc");
    let prot_pts = nc_waypoints(&prot_txt);
    // At cut depth z=10, flute r=3 + req 2.0 = 5.0 outside [-6, 6] => at least outside (-10.99, 10.99).
    for p in prot_pts.iter().filter(|p| p[2] < 24.0 - 1e-3) {
        let dx = (p[0].abs() - 6.0).max(0.0);
        let dy = (p[1].abs() - 6.0).max(0.0);
        let dist = dx.hypot(dy);
        assert!(
            dist >= 5.0 - 1e-2,
            "cut waypoint {p:?} came closer ({dist:.3} mm) than 5.0 mm to tower [-6..6]"
        );
    }

    // Zigzag + Ramp, OffsetRings + KeepDown, and Rest (entered_tool) all stay clear and verify clean.
    for (patch, label) in [
        (json!({ "strategy": "zigzag", "entry": "ramp" }), "zigzag+ramp"),
        (json!({ "strategy": "offset_rings", "entry": "helix", "links": { "pass": "keep_down", "level": "keep_down" } }), "offset_rings+keep_down"),
        (json!({
            "strategy": "waterline",
            "entry": "helix",
            "links": null,
            "rest": { "previous_tool_diameter": 12.0, "previous_corner_radius": 0.0, "previous_stock_to_leave": 0.0, "allowance": 0.5 }
        }), "rest+entered_tool"),
    ] {
        c.ok("edit_operation", json!({ "name": op_name, "params": patch }));
        let g = c.ok("generate", json!({ "name": op_name }));
        assert_eq!(g["generated"][0]["status"], json!("ok"), "{label}: {g}");
        let v = c.ok("verify", json!({}));
        assert_eq!(v["ok"], json!(true), "{label}: {v}");
    }

    // Tilted (3+2) 2D Pocket with Do not touch also generates & verifies clean.
    let tilted = c.ok("add_operation", json!({
        "kind": "2D Pocket",
        "tool": "SteppedMill",
        "source": "plate",
        "params": {
            "stepover": 2.5,
            "stepdown": 13.0,
            "top_z": { "reference": "fixed", "offset": 28.0 },
            "bottom_z": { "reference": "fixed", "offset": 15.0 },
            "clearance_z": { "reference": "fixed", "offset": 45.0 },
            "retract_z": { "reference": "fixed", "offset": 35.0 },
            "tilt": { "a_deg": 5.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] }
        }
    }))["operation"].as_str().expect("tilted op").to_owned();
    c.ok("set_operation_do_not_touch", json!({
        "operation": tilted,
        "clearance": 1.0,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    let tgen = c.ok("generate", json!({ "name": tilted }));
    assert_eq!(tgen["generated"][0]["status"], json!("ok"), "{tgen}");
    let tver = c.ok("verify", json!({ "name": tilted }));
    assert_eq!(tver["ok"], json!(true), "{tver}");
    assert!(
        !tver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| f["kind"] == json!("avoid_hit"))),
        "tilted op must have zero avoid_hit findings: {tver}"
    );

    // Covering the entire plate with a protected face refuses generation naming the item and blocks post.
    let blocked_op = c.ok("add_operation", json!({
        "kind": "2D Pocket",
        "tool": "SteppedMill",
        "source": "plate",
        "params": {
            "stepover": 2.5,
            "stepdown": 5.0,
            "top_z": { "reference": "fixed", "offset": 24.0 },
            "bottom_z": { "reference": "fixed", "offset": 12.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 },
            "retract_z": { "reference": "fixed", "offset": 26.0 }
        }
    }))["operation"].as_str().expect("blocked op").to_owned();
    c.ok("set_operation_do_not_touch", json!({
        "operation": blocked_op,
        "clearance": 16.0,
        "picks": [{ "model": "plate", "id": plate_top }]
    }));
    let blocked_err = c.refused("generate", json!({ "name": blocked_op }));
    assert!(
        blocked_err.contains("plate") && blocked_err.contains("Do not touch"),
        "expected protected item name in refusal: {blocked_err}"
    );
    let blocked_nc = dir.join("blocked_impossible.nc");
    let post_refused = c.refused("post", json!({ "output": blocked_nc.display().to_string(), "post": "Fanuc" }));
    assert!(!blocked_nc.exists(), "blocked post must never create NC file: {post_refused}");

    // Live post gate catches a moved protected model after 2D Pocket generation.
    c.ok("delete_operation", json!({ "name": blocked_op }));
    c.ok("delete_operation", json!({ "name": tilted }));
    c.ok("edit_operation", json!({
        "name": op_name,
        "params": { "strategy": "waterline", "entry": "helix", "rest": null }
    }));
    c.ok("generate", json!({ "name": op_name }));
    assert_eq!(c.ok("verify", json!({}))["ok"], json!(true));
    c.ok("move_model", json!({ "name": "tower", "position": [22.0, 0.0, 0.0] }));
    assert_eq!(c.ok("verify", json!({}))["ok"], json!(false));
    let moved_nc = dir.join("moved_blocked.nc");
    let moved_err = c.refused("post", json!({ "output": moved_nc.display().to_string(), "post": "Fanuc" }));
    assert!(!moved_nc.exists(), "post must never create NC file after avoid violation: {moved_err}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pocket2d_without_do_not_touch_gives_identical_toolpath() {
    let (dir, mut c, plate_top, tower_top_face, _edge, _vert) = setup_plate_and_tower("pocket2d_unchanged");
    let op_name = c.ok("add_operation", json!({
        "kind": "2D Pocket",
        "tool": "SteppedMill",
        "params": {
            "stepover": 2.5,
            "stepdown": 7.0,
            "stock_to_leave": 0.5,
            "strategy": "waterline",
            "entry": "helix",
            "helix_radius": 1.5,
            "top_z": { "reference": "fixed", "offset": 24.0 },
            "bottom_z": { "reference": "fixed", "offset": 10.0 },
            "clearance_z": { "reference": "fixed", "offset": 35.0 },
            "retract_z": { "reference": "fixed", "offset": 26.0 }
        }
    }))["operation"].as_str().expect("op name").to_owned();
    c.ok("set_operation_geometry", json!({
        "operation": op_name,
        "picks": [{ "model": "plate", "id": plate_top }]
    }));
    // Remove tower so post succeeds cleanly for the baseline comparison.
    c.ok("delete_model", json!({ "name": "tower" }));
    c.ok("generate", json!({ "name": op_name }));
    let nc_a = dir.join("a.nc");
    c.ok("post", json!({ "output": nc_a.display().to_string(), "post": "Fanuc" }));
    let txt_a = std::fs::read_to_string(&nc_a).expect("read baseline nc");

    let saved = dir.join("saved.camproj");
    c.ok("save_project", json!({ "path": saved.display().to_string() }));
    let w = new_world();
    project::load(&w, &saved).expect("load project");
    let ent = model::find_by_name(&w, &op_name).expect("op entity");
    let op = model::operation_of(&w, &ent).expect("op");
    let (tp_plain, _) = operation::generate(&w, &op, &op_name).expect("plain generate");
    let cached = model::toolpath_of(&w, &ent).expect("cached toolpath");
    assert_eq!(tp_plain, cached.path, "2D Pocket without Do not touch must match plain toolpath");

    // Verify clearing Do not touch (omit picks, 0.0 clearance) keeps byte-identical NC.
    let _ = tower_top_face;
    c.ok("set_operation_do_not_touch", json!({
        "operation": op_name,
        "clearance": 0.0
    }));

    // Verify re-posting gives byte-identical NC.
    let nc_b = dir.join("b.nc");
    c.ok("generate", json!({ "name": op_name }));
    c.ok("post", json!({ "output": nc_b.display().to_string(), "post": "Fanuc" }));
    assert_eq!(std::fs::read_to_string(&nc_b).expect("read second nc"), txt_a);

    let _ = std::fs::remove_dir_all(&dir);
}

fn assert_nc_clears_tower_box(nc_path: &std::path::Path, origin: [f64; 3], req: f64, bounds: ([f64; 3], [f64; 3])) {
    let txt = std::fs::read_to_string(nc_path).expect("read nc");
    let pts = nc_waypoints(&txt);
    assert!(!pts.is_empty(), "expected NC waypoints in {}", nc_path.display());
    let ([x0, y0, z0], [x1, y1, z1]) = bounds;
    let bands = [("flute", 3.0, 0.0, 15.0), ("shank", 6.0, 15.0, 27.0), ("holder", 14.0, 27.0, 47.0)];
    for raw in pts {
        let p = [raw[0] + origin[0], raw[1] + origin[1], raw[2] + origin[2]];
        let dx = if p[0] < x0 { x0 - p[0] } else if p[0] > x1 { p[0] - x1 } else { 0.0 };
        let dy = if p[1] < y0 { y0 - p[1] } else if p[1] > y1 { p[1] - y1 } else { 0.0 };
        let xy = dx.hypot(dy);
        for (name, r, lo, hi) in bands {
            let dz = (z0 - (p[2] + hi)).max(p[2] + lo - z1).max(0.0);
            let gap = (xy - r).max(0.0).hypot(dz);
            assert!(gap >= req - 0.02, "{name} came within {gap:.3} mm of tower at setup {p:?}");
        }
    }
}

#[test]
fn pocket2d_do_not_touch_with_turned_wcs_keeps_full_tool_clear() {
    for (tag, deg, origin) in [
        ("pocket2d_yaw_pos", 30.0_f64, [25.0, -15.0, 0.0]),
        ("pocket2d_yaw_neg", -30.0_f64, [-18.0, 14.0, 0.0]),
    ] {
        let (dir, mut c, plate_top, tower_top_face, tower_edge, _vert) = setup_plate_and_tower(tag);
        let half = (deg * 0.5).to_radians();
        c.ok("set_wcs", json!({
            "origin": origin,
            "rotation": [0.0, 0.0, half.sin(), half.cos()]
        }));
        let op_name = c.ok("add_operation", json!({
            "kind": "2D Pocket",
            "tool": "SteppedMill",
            "params": {
                "stepover": 2.5,
                "stepdown": 7.0,
                "stock_to_leave": 0.5,
                "strategy": "waterline",
                "entry": "helix",
                "helix_radius": 1.5,
                "top_z": { "reference": "fixed", "offset": 24.0 },
                "bottom_z": { "reference": "fixed", "offset": 10.0 },
                "clearance_z": { "reference": "fixed", "offset": 35.0 },
                "retract_z": { "reference": "fixed", "offset": 26.0 }
            }
        }))["operation"].as_str().expect("op name").to_owned();
        c.ok("set_operation_geometry", json!({
            "operation": op_name,
            "picks": [{ "model": "plate", "id": plate_top }]
        }));
        c.ok("set_operation_do_not_touch", json!({
            "operation": op_name,
            "clearance": 1.5,
            "picks": [
                { "model": "tower", "id": tower_top_face },
                { "model": "tower", "id": tower_edge }
            ]
        }));

        let generated = c.ok("generate", json!({ "name": op_name }));
        assert_eq!(generated["generated"][0]["status"], json!("ok"), "{tag}: {generated}");
        let ver = c.ok("verify", json!({}));
        assert_eq!(ver["ok"], json!(true), "{tag}: {ver}");
        assert!(
            !ver["findings"].as_array().is_some_and(|fs| fs.iter().any(|f| matches!(f["kind"].as_str(), Some("avoid_hit" | "gouge")))),
            "{tag}: Pocket under turned WCS must have zero avoid_hit or gouge findings: {ver}"
        );

        let proj = dir.join("pocket_yaw.camproj");
        c.ok("save_project", json!({ "path": proj.display().to_string() }));
        let w = new_world();
        project::load(&w, &proj).expect("reload saved pocket project");
        let live = operation::avoid::live_avoid_problems(&w);
        assert!(live.is_empty(), "{tag}: clean saved pocket has no live avoid problems: {live:?}");
        let op_ent = model::find_by_name(&w, &op_name).expect("op entity");
        let cache = model::toolpath_of(&w, &op_ent).expect("cached pocket toolpath");
        assert!(
            !cache.path.notes.iter().any(|n| n.contains("violated")),
            "{tag}: unexpected violation note: {:?}",
            cache.path.notes
        );

        let nc = dir.join("pocket_yaw.nc");
        let posted = c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert!(posted["lines"].as_u64().is_some_and(|n| n > 0));
        assert_nc_clears_tower_box(&nc, origin, 2.0, ([-6.0, -6.0, 0.0], [6.0, 6.0, 24.0]));

        // Zigzag + ramp under the same turned WCS also clears the tower and posts cleanly.
        c.ok("edit_operation", json!({
            "name": op_name,
            "params": { "strategy": "zigzag", "entry": "ramp" }
        }));
        let zg = c.ok("generate", json!({ "name": op_name }));
        assert_eq!(zg["generated"][0]["status"], json!("ok"), "{tag} zigzag: {zg}");
        let zv = c.ok("verify", json!({}));
        assert_eq!(zv["ok"], json!(true), "{tag} zigzag: {zv}");
        let nc_zz = dir.join("pocket_yaw_zz.nc");
        let zp = c.ok("post", json!({ "output": nc_zz.display().to_string(), "post": "Fanuc" }));
        assert!(zp["lines"].as_u64().is_some_and(|n| n > 0));
        assert_nc_clears_tower_box(&nc_zz, origin, 2.0, ([-6.0, -6.0, 0.0], [6.0, 6.0, 24.0]));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn offset2d_and_pocket3d_do_not_touch_with_turned_wcs_keep_full_tool_clear() {
    for (tag, deg, origin) in [
        ("other_yaw_pos", 30.0_f64, [25.0, -15.0, 0.0]),
        ("other_yaw_neg", -30.0_f64, [-18.0, 14.0, 0.0]),
    ] {
        let (dir, mut c, plate_top, tower_top_face, tower_edge, _vert) = setup_plate_and_tower(tag);
        let half = (deg * 0.5).to_radians();
        c.ok("set_wcs", json!({
            "origin": origin,
            "rotation": [0.0, 0.0, half.sin(), half.cos()]
        }));

        let offset_op = c.ok("add_operation", json!({
            "kind": "2D Offset",
            "tool": "SteppedMill",
            "params": {
                "stepover": 2.5,
                "stepdown": 7.0,
                "stock_to_leave": 0.5,
                "top_z": { "reference": "fixed", "offset": 24.0 },
                "bottom_z": { "reference": "fixed", "offset": 10.0 },
                "clearance_z": { "reference": "fixed", "offset": 35.0 },
                "retract_z": { "reference": "fixed", "offset": 26.0 }
            }
        }))["operation"].as_str().expect("offset op").to_owned();
        c.ok("set_operation_geometry", json!({
            "operation": offset_op,
            "picks": [{ "model": "plate", "id": plate_top }]
        }));
        c.ok("set_operation_do_not_touch", json!({
            "operation": offset_op,
            "clearance": 1.5,
            "picks": [
                { "model": "tower", "id": tower_top_face },
                { "model": "tower", "id": tower_edge }
            ]
        }));
        let og = c.ok("generate", json!({ "name": offset_op }));
        assert_eq!(og["generated"][0]["status"], json!("ok"), "{tag} offset2d: {og}");
        let ov = c.ok("verify", json!({ "name": offset_op }));
        assert_eq!(ov["ok"], json!(true), "{tag} offset2d: {ov}");
        let nc_off = dir.join("offset_yaw.nc");
        let op_post = c.ok("post", json!({ "output": nc_off.display().to_string(), "post": "Fanuc" }));
        assert!(op_post["lines"].as_u64().is_some_and(|n| n > 0));
        assert_nc_clears_tower_box(&nc_off, origin, 2.0, ([-6.0, -6.0, 0.0], [6.0, 6.0, 24.0]));

        c.ok("delete_operation", json!({ "name": offset_op }));

        let p3_op = c.ok("add_operation", json!({
            "kind": "3D Pocket",
            "tool": "SteppedMill",
            "source": "plate",
            "params": {
                "stepover": 2.8,
                "stepdown": 6.0,
                "stock_to_leave": 0.5,
                "strategy": "waterline",
                "entry": "helix",
                "top_z": { "reference": "fixed", "offset": 24.0 },
                "bottom_z": { "reference": "fixed", "offset": 12.0 },
                "clearance_z": { "reference": "fixed", "offset": 35.0 },
                "retract_z": { "reference": "fixed", "offset": 26.0 }
            }
        }))["operation"].as_str().expect("pocket3d op").to_owned();
        c.ok("set_operation_do_not_touch", json!({
            "operation": p3_op,
            "clearance": 1.0,
            "picks": [{ "model": "tower", "id": tower_top_face }]
        }));
        let p3g = c.ok("generate", json!({ "name": p3_op }));
        assert_eq!(p3g["generated"][0]["status"], json!("ok"), "{tag} pocket3d: {p3g}");
        let p3v = c.ok("verify", json!({ "name": p3_op }));
        assert_eq!(p3v["ok"], json!(true), "{tag} pocket3d: {p3v}");
        let nc_p3 = dir.join("pocket3d_yaw.nc");
        let p3_post = c.ok("post", json!({ "output": nc_p3.display().to_string(), "post": "Fanuc" }));
        assert!(p3_post["lines"].as_u64().is_some_and(|n| n > 0));
        assert_nc_clears_tower_box(&nc_p3, origin, 1.5, ([-6.0, -6.0, 0.0], [6.0, 6.0, 24.0]));

        // Trochoidal slot does not support 'Do not touch' under a turned WCS either.
        let tslot = c.ok("add_operation", json!({ "kind": "Trochoidal slot", "tool": "SteppedMill" }))["operation"]
            .as_str()
            .expect("trochoidal slot")
            .to_owned();
        let unsup = c.refused("set_operation_do_not_touch", json!({
            "operation": tslot,
            "picks": [{ "model": "tower", "id": tower_top_face }]
        }));
        assert!(unsup.contains("Trochoidal"), "{tag}: {unsup}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
