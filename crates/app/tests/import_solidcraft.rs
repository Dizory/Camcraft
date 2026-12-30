//! A Solidcraft `.sc` design opens as a model (#1456): its cached final
//! body, meshed by the kernel's machining mesh, lands through the one model
//! import (Model > Open, viewport drop and MCP `import_model` all call it).
//! A damaged or unsupported `.sc` is refused by name, with the kernel
//! reader's own reason, and enters no history.
//!
//! Gate map (M4.4): covers camcraft_geometry::solidcraft,
//! app::geometry::import, app::commands::import_model, app::mcp::tools,
//! app::mcp::model_link_tools::solidcraft, camcraft_geometry::solidcraft::bodies,
//! app::commands::solidcraft_selection, app::commands::set_stock,
//! app::commands::stock_source_only, app::stock_print,
//! app::source_faces, app::commands::update_model,
//! app::commands::repair_model, app::commands::delete_entity.

// #3915: the SolidCraft face names beside a model's facets.
#[path = "import_solidcraft/source_faces.rs"]
mod source_faces;

use std::path::{Path, PathBuf};

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::import;
use camcraft_app::mcp::Server;
use serde_json::{json, Value};

fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/solidcraft_for_beginners.sc")
}

fn tmp(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-sc-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir");
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("write tmp file");
    path
}

#[test]
#[ignore = "heavy lane (#1456 Solidcraft sample): meshes the sample at the 0.005 mm chord, ~100 s in debug - run with --release -- --ignored"]
fn the_sample_design_imports_at_its_design_box() {
    let graded = import::load_model_graded(&sample()).expect("the Solidcraft sample must import");
    let b = graded.mesh.bounds().expect("a non-empty mesh");
    // The design's own box (the kernel pin reads the same numbers).
    for (got, want) in [
        (b.min.x, -62.5),
        (b.min.y, -62.5),
        (b.min.z, 0.0),
        (b.max.x, 62.5),
        (b.max.y, 62.5),
        (b.max.z, 85.0),
    ] {
        assert!((got - want).abs() < 0.01, "bounds {b:?}");
    }
    assert!(graded.open.is_none(), "the machining mesh is watertight");
    assert!(graded.coarse_mm.is_none(), "meshed at the importer's chord cap");
    let cmd = ImportModel::new(&sample()).expect("the import command takes the sample");
    assert_eq!(cmd.name(), "solidcraft_for_beginners");
}

#[test]
fn damaged_and_unsupported_sc_files_are_refused_by_name() {
    let bytes = std::fs::read(sample()).expect("read the sample");
    let not_zip = tmp("text.sc", b"this is not a Solidcraft design");
    let cut = tmp("cut.sc", &bytes[..bytes.len() / 2]);
    let empty = tmp("empty.sc", b"");
    for (path, want) in [(&not_zip, "Solidcraft"), (&cut, "Solidcraft"), (&empty, "empty")] {
        let err = match import::load_model(path) {
            Ok(_) => panic!("{} must be refused", path.display()),
            Err(e) => e.to_string(),
        };
        assert!(err.contains(want), "{}: {err}", path.display());
    }
    // The kernel reader's own reason is in the message, not a generic one.
    let err = import::load_model(&not_zip).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(err.contains("import_solidcraft") || err.contains("ZIP") || err.contains("zip"), "{err}");
}

#[test]
fn a_facet_budget_is_refused_for_a_solidcraft_design() {
    let err = ImportModel::within(&sample(), Some(1_000_000)).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(err.contains("STEP files only"), "{err}");
}

fn call(server: &mut Server, id: i64, name: &str, args: Value) -> Value {
    let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
    server.handle(&msg).expect("a request gets a response")["result"].clone()
}

fn server() -> Server {
    let mut server = Server::new();
    let init = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    server.handle(&init).expect("initialize");
    server
}

fn models(server: &mut Server) -> usize {
    let job = call(server, 9, "get_job", json!({}));
    job["structuredContent"]["models"].as_array().map_or(0, Vec::len)
}

#[test]
fn mcp_import_model_refuses_a_damaged_solidcraft_design_by_name() {
    let mut server = server();
    let bad = tmp("bad.sc", b"PK\x03\x04 not really");
    let refused = call(&mut server, 1, "import_model", json!({ "path": bad.display().to_string() }));
    assert_eq!(refused["isError"], json!(true), "{refused}");
    let text = refused["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("Solidcraft design refused"), "{text}");
    assert_eq!(models(&mut server), 0, "a refused design lands no model");
}

#[test]
#[ignore = "heavy lane (#1456 Solidcraft sample): meshes the sample at the 0.005 mm chord, ~100 s in debug - run with --release -- --ignored"]
fn mcp_import_model_opens_a_solidcraft_design() {
    let mut server = server();
    let ok = call(&mut server, 1, "import_model", json!({ "path": sample().display().to_string() }));
    assert_ne!(ok["isError"], json!(true), "{ok}");
    assert_eq!(models(&mut server), 1, "the design landed as one model");
}

#[test]
fn solidcraft_extension_routes_to_the_sc_importer_case_insensitively() {
    for name in ["part.solidcraft", "part.SoLiDcRaFt"] {
        assert_eq!(import::format_from_path(Path::new(name)).expect("Solidcraft extension alias"), import::Format::Solidcraft);
    }
}

#[test]
fn mcp_solidcraft_extension_refuses_a_damaged_design_by_name() {
    let mut server = server();
    let bad = tmp("bad.solidcraft", b"PK\x03\x04 not really");
    let refused = call(&mut server, 1, "import_model", json!({ "path": bad.display().to_string() }));
    assert_eq!(refused["isError"], json!(true), "{refused}");
    let text = refused["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("Solidcraft design refused"), "{text}");
    assert_eq!(models(&mut server), 0, "a refused design lands no model");
    std::fs::remove_dir_all(bad.parent().expect("temp directory")).expect("remove temp directory");
}

#[test]
#[ignore = "heavy lane (#2445 Solidcraft alias): meshes the sample at the 0.005 mm chord, ~100 s in debug"]
fn mcp_solidcraft_extension_opens_the_cached_final_body() {
    // The sample includes cache/thumbnail.json and cache/thumbnail.png; neither is model data.
    let bytes = std::fs::read(sample()).expect("read sample");
    let path = tmp("alias.solidcraft", &bytes);
    let mut server = server();
    let ok = call(&mut server, 1, "import_model", json!({ "path": path.display().to_string() }));
    assert_ne!(ok["isError"], json!(true), "{ok}");
    assert_eq!(models(&mut server), 1, "the design landed as one model");
    std::fs::remove_dir_all(path.parent().expect("temp directory")).expect("remove temp directory");
}

fn body_source(server: &mut Server) -> (String, Value) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/models/sc_component_linked_twice.sc")
        .display()
        .to_string();
    let listed = call(server, 1, "solidcraft_bodies", json!({ "path": path }));
    assert_ne!(listed["isError"], json!(true), "{listed}");
    (path, listed["structuredContent"].clone())
}

#[test]
fn mcp_imports_selected_solidcraft_occurrences_as_one_unlinked_edit() {
    let mut server = server();
    let (path, listed) = body_source(&mut server);
    let digest = listed["sha256"].as_str().expect("source digest");
    assert_eq!(digest.len(), 64);
    let items = listed["items"].as_array().expect("listed occurrences");
    assert_eq!(items.len(), 2);
    for (id, (occurrence, label, x)) in [(2, "part:1", 0.0), (4, "part:2", 60.0)].into_iter().enumerate() {
        let item = &items[id];
        assert_eq!(item["id"], json!(id));
        assert_eq!(item["body"], "Plate");
        assert_eq!(item["component"], 1);
        assert_eq!(item["occurrence"], occurrence);
        assert_eq!(item["label"], label);
        assert_eq!(item["transform"][3][0].as_f64(), Some(x));
    }
    assert_eq!(models(&mut server), 0, "listing changes no models");

    let imported = call(&mut server, 2, "solidcraft_bodies", json!({
        "path": path, "sha256": digest,
        "selection": [{ "id": 1, "name": "Second" }, { "id": 0, "name": "First" }],
    }));
    assert_ne!(imported["isError"], json!(true), "{imported}");
    let result = &imported["structuredContent"];
    assert_eq!(result["linked"], false);
    let rows = result["models"].as_array().expect("imported models");
    assert_eq!(rows.len(), 2);
    for (row, (id, name)) in rows.iter().zip([(1, "Second"), (0, "First")]) {
        assert_eq!(row["id"], id);
        assert_eq!(row["name"], name);
        assert!(row["facets"].as_u64().is_some_and(|count| count > 0));
    }

    for after_redo in [false, true] {
        let job = call(&mut server, 3, "get_job", json!({}));
        let placed = job["structuredContent"]["models"].as_array().expect("job models");
        assert_eq!(placed.len(), 2);
        for (name, lo, hi) in [("First", 0.0, 40.0), ("Second", 60.0, 100.0)] {
            let model = placed.iter().find(|row| row["name"] == name).expect("named model");
            assert!(model["source"].is_null(), "{model}");
            for (bound, want) in [("min", lo), ("max", hi)] {
                let x = model["bounds"][bound][0].as_f64().expect("world bound");
                assert!((x - want).abs() < 1e-6, "{name} {bound}: {x}");
            }
            let faces = call(&mut server, 4, "list_features", json!({ "model": name, "kinds": ["faces"] }));
            let rows = faces["structuredContent"]["faces"].as_array().expect("model faces");
            assert_eq!(rows.len(), 6);
            assert!(rows.iter().any(|row| row["source_name"].as_str()
                .is_some_and(|source| source.starts_with("F3:link:"))), "{faces}");
        }
        if !after_redo {
            let undo = call(&mut server, 5, "undo", json!({}));
            assert_ne!(undo["isError"], json!(true), "{undo}");
            assert_eq!(models(&mut server), 0, "one undo removes both models");
            let redo = call(&mut server, 6, "redo", json!({}));
            assert_ne!(redo["isError"], json!(true), "{redo}");
        }
    }
}

#[test]
fn mcp_refuses_invalid_solidcraft_selections_without_landing_any_model() {
    let mut server = server();
    let (path, listed) = body_source(&mut server);
    let digest = listed["sha256"].as_str().expect("source digest");
    let stale = "0".repeat(64);
    let existing = call(&mut server, 2, "solidcraft_bodies", json!({
        "path": path, "sha256": digest, "selection": [{ "id": 0, "name": "Existing" }],
    }));
    assert_ne!(existing["isError"], json!(true), "{existing}");
    assert_eq!(models(&mut server), 1, "only the requested body lands");
    let before = call(&mut server, 3, "get_job", json!({}));
    for (sha256, id, name) in [
        (digest, 0, "Existing"), (digest, 1, "Duplicate"),
        (digest, 0, "New"), (digest, 0, "Stock"), (digest, 0, "   "),
        (digest, 99, "Missing"), (stale.as_str(), 0, "Stale"),
    ] {
        let refused = call(&mut server, 4, "solidcraft_bodies", json!({
            "path": path, "sha256": sha256,
            "selection": [{ "id": 1, "name": "New" }, { "id": id, "name": name }],
        }));
        assert_eq!(refused["isError"], true, "{name}: {refused}");
        assert_eq!(call(&mut server, 3, "get_job", json!({})), before, "{name}");
    }
    for args in [
        json!({"path": path, "sha256": digest}),
        json!({"path": path, "selection": [{"id": 0, "name": "New"}]}),
        json!({"path": path, "sha256": digest, "selection": []}),
        json!({"path": path, "sha256": digest, "selection": [{"id": -1, "name": "New"}]}),
        json!({"path": path, "sha256": digest, "selection": [{"id": 0, "name": "New", "linked": true}]}),
    ] {
        let refused = call(&mut server, 4, "solidcraft_bodies", args);
        assert_eq!(refused["isError"], true, "{refused}");
        assert_eq!(call(&mut server, 3, "get_job", json!({})), before);
    }
    let undo = call(&mut server, 5, "undo", json!({}));
    assert_ne!(undo["isError"], json!(true), "{undo}");
    assert_eq!(models(&mut server), 0, "refusals add no undo step");
}

#[cfg(not(target_arch = "wasm32"))]
mod selection_roles {
    use camcraft_app::commands::solidcraft_selection::{Role, prepare};
    use camcraft_app::commands::{CreateSetup, SetStock};
    use camcraft_app::geometry::solidcraft::{Bodies, Snapshot};
    use camcraft_app::schema::Location;
    use camcraft_app::session::Session;
    use camcraft_app::stock::StockShape;
    use camcraft_app::{fixture, model, model_source, setup, stock_source};

    fn snapshots(data: &[u8], ids: &[usize]) -> Vec<Snapshot> {
        Bodies::read(data)
            .expect("catalog")
            .selected(ids, 1_000, super::import::step::CHORD_CAP)
            .expect("placed bodies")
    }

    const PLATE: &[u8] = include_bytes!("../../../testdata/models/sc_root_box_0_62.sc");
    const COPIES: &[u8] = include_bytes!("../../../testdata/models/sc_component_linked_twice.sc");
    const MOVED: &[u8] = include_bytes!("../../../testdata/models/sc_component_moved.sc");

    #[test]
    fn selected_models_fixtures_and_stock_keep_placement_and_undo_together() {
        let mut job = Session::new();
        job.execute(CreateSetup::new(job.world(), Some("Upper"), None).expect("setup"));
        let old_shape = StockShape::Box {
            dx: 50.0,
            dy: 35.0,
            dz: 12.0,
        };
        job.execute(
            SetStock::new(job.world(), old_shape.clone(), Location::default()).expect("old stock"),
        );
        let stock_name = setup::stock_entity_name(job.world(), Some("Upper"));
        let stock = model::find_by_name(job.world(), &stock_name).expect("stock");
        let old_facets = model::facets_of(job.world(), &stock).expect("old facets");

        let rows: Vec<_> = [
            ("Plate", Role::Model),
            ("Clamp A", Role::Fixture),
            ("Clamp B", Role::Fixture),
            ("Blank", Role::Stock),
        ]
        .into_iter()
        .zip(
            snapshots(PLATE, &[0])
                .into_iter()
                .chain(snapshots(COPIES, &[0, 1]))
                .chain(snapshots(MOVED, &[0])),
        )
        .map(|((name, role), body)| (name.to_owned(), role, body))
        .collect();
        let cmd = prepare(job.world(), Some("Upper"), rows).expect("selection");
        assert!(
            model::model_entities(job.world()).is_empty(),
            "prepare is read-only"
        );
        job.execute(cmd);
        for redo in [false, true] {
            let world = job.world();
            for (name, x, z, is_fixture) in [
                ("Plate", 0.0, 0.0, false),
                ("Clamp A", 0.0, 0.0, true),
                ("Clamp B", 60.0, 0.0, true),
                ("Blank", 0.0, 20.0, false),
            ] {
                let entity = model::find_by_name(world, name).expect("selected model");
                assert!(model_source::of(world, &entity).is_none());
                let bounds = model::entity_world_aabb(world, &entity).expect("bounds");
                assert!((bounds.min.x - x).abs() < 1e-6 && (bounds.max.x - x - 40.0).abs() < 1e-6);
                assert!((bounds.min.z - z).abs() < 1e-6 && (bounds.max.z - z - 10.0).abs() < 1e-6);
                let binding = fixture::def_of(world, &entity);
                assert_eq!(binding.is_some(), is_fixture);
                if let Some(binding) = binding {
                    assert_eq!(binding.setup.as_deref(), Some("Upper"));
                }
            }
            let blank = model::find_by_name(world, "Blank").expect("blank model");
            let stock = model::find_by_name(world, &stock_name).expect("copied stock");
            assert_eq!(
                model::stock_def_of(world, &stock),
                Some(StockShape::FromModel {
                    source: "Blank".into()
                })
            );
            assert_eq!(
                model::facets_of(world, &stock),
                model::facets_of(world, &blank)
            );
            assert_eq!(stock_source::stock_only_model(world), Some(blank));
            if !redo {
                assert!(job.undo());
                let world = job.world();
                assert!(model::model_entities(world).is_empty());
                let stock = model::find_by_name(world, &stock_name).expect("restored stock");
                assert_eq!(model::stock_def_of(world, &stock), Some(old_shape.clone()));
                assert_eq!(model::facets_of(world, &stock), Some(old_facets.clone()));
                assert!(job.redo());
            }
        }
    }

    #[test]
    fn invalid_role_choices_leave_stock_models_and_history_unchanged() {
        let mut job = Session::new();
        let shape = StockShape::Box {
            dx: 50.0,
            dy: 35.0,
            dz: 12.0,
        };
        job.execute(
            SetStock::new(job.world(), shape.clone(), Location::default()).expect("existing stock"),
        );
        let rev = job.revision();
        let [body] = snapshots(PLATE, &[0]).try_into().expect("one body");
        for (setup, name, role, want) in [
            (None, "Blank", Role::Fixture, "Blank"),
            (None, "Second", Role::Stock, "at most one stock"),
            (None, "Stock", Role::Model, "reserved"),
            (
                Some("Removed setup"),
                "Second",
                Role::Model,
                "Removed setup",
            ),
        ] {
            let refused = prepare(
                job.world(),
                setup,
                vec![
                    ("Blank".to_owned(), Role::Stock, body.clone()),
                    (name.to_owned(), role, body.clone()),
                ],
            );
            let why = refused.err().expect("refuse batch").to_string();
            assert!(why.contains(want), "{why}");
            assert_eq!(job.revision(), rev);
            assert!(model::model_entities(job.world()).is_empty());
            let stock = model::find_by_name(job.world(), "Stock").expect("old stock");
            assert_eq!(
                model::stock_def_of(job.world(), &stock),
                Some(shape.clone())
            );
        }
    }
}
