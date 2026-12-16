//! The modeled-thread note on an operation row of `generate` and `verify`
//! (#6374, slice S4, the owner's rule: a tap or thread-mill check that is
//! flagged by the modeled crests shows the named state "modeled thread, not
//! replaced yet"). The note is added to the row. It changes no status, no
//! warning count, no blocking flag and no finding: the verdict is the
//! generator's and the check's own. It states one fact about a hole and
//! gives no cause for any finding: the same note stands on a clean row.
//!
//! Provenance: our own readout over `thread_holes`; no vendor material consulted.

use serde_json::{Value, json};

use crate::operation::{OpParams, SrcRef};
use crate::script::Env;
use crate::thread_holes::{Named, held_by, named};
use crate::{drilling::Hole, model};

/// The holes that an operation drills, bores or threads, with the model that
/// they were found on.
fn holes_and_model(params: &OpParams, src: &SrcRef) -> Option<(Vec<Hole>, String)> {
    let SrcRef::Entity(model_name) = src else { return None };
    let holes = match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, external: false, .. } => holes.clone(),
        _ => return None,
    };
    Some((holes, model_name.clone()))
}

/// The notes of operation `key`, or `None` when it has nothing to say.
fn notes_of(env: &Env, key: &str) -> Option<Vec<Value>> {
    let e = model::find_by_name(&env.world, key)?;
    let op = model::operation_of(&env.world, &e)?;
    let (holes, model_name) = holes_and_model(&op.params, &op.src)?;
    let entity = model::find_by_name(&env.world, &model_name)?;
    match named(&env.world, &entity, op.setup.as_deref()) {
        Named::NotApplicable => None,
        Named::NotChecked(why) => Some(vec![json!({ "threads_checked": "not_checked", "note": why })]),
        Named::Checked { ranges_valid: false, .. } => Some(vec![json!({
            "threads_checked": "not_checked",
            "note": "threads not checked: the model changed since the scan; run detect_threads",
        })]),
        Named::Checked { threads, .. } => {
            let mut out = Vec::new();
            for (i, hole) in holes.iter().enumerate() {
                let ids = held_by(&threads, hole);
                for t in threads.iter().filter(|t| ids.contains(&t.id)) {
                    out.push(json!({
                        "hole": i + 1,
                        "thread": t.label,
                        "thread_id": t.id,
                        "replaced": false,
                        "note": format!("this hole holds modeled thread {}, not replaced yet", t.label),
                    }));
                }
            }
            (!out.is_empty()).then_some(out)
        }
    }
}

/// Add `modeled_thread_notes` to one row (it has a `key`) that has a note.
/// The row and its notes come from one read of one world, so a caller never
/// gets the verdict of one operation with the notes of another.
pub(super) fn annotate_row(env: &Env, row: &mut Value) {
    let Some(key) = row["key"].as_str().map(str::to_owned) else { return };
    if let Some(notes) = notes_of(env, &key) {
        row["modeled_thread_notes"] = Value::Array(notes);
    }
}

/// [`annotate_row`] for each row of an array.
pub(super) fn annotate(env: &Env, rows: &mut Value) {
    for row in rows.as_array_mut().into_iter().flatten() {
        annotate_row(env, row);
    }
}
