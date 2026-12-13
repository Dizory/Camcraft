//! Provenance: CamCraft's status rules for both refused and incomplete paths.
//! Gate map: app::mcp (get_job), app::script (op_view, mark_incomplete).

use super::{generated, row};
use camcraft_app::{model, operation, project, script, world};
use camcraft_app::verify::Warning;
use serde_json::json;

fn assert_refusal(tag: &str, warning: Option<Warning>, expected: &str) {
    let (mut client, dir, made) = generated(tag, "axis4");
    let generated = row(&made, "generated");
    assert_eq!(generated["status"], "incomplete", "the unmodified path has no hold");
    let skipped = generated["skipped"].as_u64().expect("skipped stretches");
    assert!(skipped > 0);

    let path = dir.join("job.camcraft");
    let args = json!({ "path": path.to_str().expect("UTF-8 temp path") });
    client.ok("save_project", args.clone());
    let world = world::new_world();
    project::load(&world, &path).expect("load generated fixture");
    let e = model::find_by_name(&world, "M1").expect("operation");
    if let Some(warning) = warning {
        let mut cache = model::toolpath_of(&world, &e).expect("stored path");
        cache.warnings.push(warning);
        e.entity_view(&world).set(cache);
    } else {
        let mut meta = model::operation_meta_of(&world, &e);
        meta.needs_review.push("Confirm the deburr edge selection".into());
        e.entity_view(&world).set(meta);
    }
    assert_eq!(operation::status_of(&world, &e), operation::OpStatus::Ok);
    project::save(&world, &path).expect("save fixture with both conditions");
    client.ok("open_project", args);

    for opts in [json!({}), json!({ "summary": true })] {
        let job = client.ok("get_job", opts);
        let op = row(&job, "operations");
        assert_eq!(op["status"], expected, "get_job: {op}");
        assert_eq!(op["skipped"], skipped, "get_job retains skip count: {op}");
    }

    let result = script::run(&format!(
        "cam.load({}); [cam.operations()[0], cam.verify('M1').operations[0]]",
        json!(path.to_str().expect("UTF-8 temp path"))
    ));
    assert!(result.ok, "{:?}", result.errors);
    let rows = result.result.as_array().expect("script operation and verify rows");
    assert_eq!(rows.len(), 2);
    for op in rows {
        assert_eq!(op["status"], expected, "script row: {op}");
        assert_eq!(op["skipped"], skipped, "script retains skip count: {op}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn unsafe_status_outweighs_incomplete_in_get_job_and_scripts() {
    assert_refusal("unsafe-skip", Some(Warning::Gouge { at: 0 }), "unsafe");
}

#[test]
fn needs_review_status_outweighs_incomplete_in_get_job_and_scripts() {
    assert_refusal("review-skip", None, "needs_review");
}

/// A setup move keeps the stamp, so a current path with skipped stretches
/// answers with the same words as get_job: "incomplete" and the count.
#[test]
fn set_operation_setup_reads_incomplete_with_the_count_like_get_job() {
    let (mut client, dir, _) = generated("setup-move", "axis4");
    client.ok("add_setup", json!({ "name": "Back", "datum_from": null }));
    let moved = client.ok("set_operation_setup", json!({ "operation": "M1", "setup": "Back" }));
    let job = client.ok("get_job", json!({}));
    let listed = row(&job, "operations");
    assert_eq!(moved["status"], listed["status"], "{moved} vs {job}");
    assert_eq!(moved["skipped"], listed["skipped"], "{moved} vs {job}");
    let _ = std::fs::remove_dir_all(dir);
}
