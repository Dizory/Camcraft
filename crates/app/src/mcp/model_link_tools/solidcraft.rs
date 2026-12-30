//! Explicit, revision-bound selection of SolidCraft snapshots (#10105).
//! Provenance: our own MCP surface over the geometry catalog and ImportModel.

use serde_json::{Map, Value, json};

use super::super::setup_tools::obj;
use super::super::tools::Tool;
use crate::script::Env;

pub(super) const TOOL: Tool = Tool {
    name: "solidcraft_bodies",
    description: "With path alone, list SolidCraft cache-10 bodies and direct rigid occurrences without changing the job. Each item gives a revision-local id, body, component, occurrence (null for root), label and column-major transform in mm. Repeat with the returned sha256 and selection to import separate unlinked snapshots at their assembly positions in one undo step. Each id and fresh model name must be unique. Refuses stale selections, nested or patterned occurrences and unsupported geometry. No roles are inferred.",
    schema,
    run,
};

fn schema() -> Value {
    let item = obj(
        json!({
            "id": { "type": "integer", "minimum": 0, "description": "Row id from this listing." },
            "name": { "type": "string", "description": "New model name, up to 256 UTF-8 bytes." }
        }),
        &["id", "name"],
    );
    obj(
        json!({
            "path": { "type": "string", "description": "SolidCraft design file with a format-10 model cache." },
            "sha256": { "type": "string", "description": "File digest returned by listing. Required with selection." },
            "selection": { "type": "array", "minItems": 1, "items": item, "description": "Rows to import in order. Omit together with sha256 to list." }
        }),
        &["path"],
    )
}

#[cfg(target_arch = "wasm32")]
fn run(_: &mut Env, _: &Map<String, Value>) -> Result<Value, String> {
    Err("SolidCraft body selection requires native CamCraft".into())
}

#[cfg(not(target_arch = "wasm32"))]
fn run(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    use super::super::tools::req_str;
    use crate::commands::{BatchCommand, Command, ImportModel};
    use crate::geometry::{import, solidcraft};
    use std::path::Path;

    if let Some(key) = a
        .keys()
        .find(|k| !matches!(k.as_str(), "path" | "sha256" | "selection"))
    {
        return Err(format!("unknown solidcraft_bodies argument {key}"));
    }
    let path = Path::new(req_str(a, "path")?);
    let bytes = crate::data_dir::read_bounded_bytes(path, solidcraft::MAX_SC_BYTES as u64)
        .map_err(|e| e.to_string())?;
    let digest = solidcraft::sha256_hex(&bytes);
    if a.contains_key("sha256") != a.contains_key("selection") {
        return Err("supply sha256 and selection together, or path alone to list bodies".into());
    }
    if a.contains_key("selection") && req_str(a, "sha256")? != digest {
        return Err("SolidCraft file changed since listing. List the bodies again.".into());
    }
    let catalog = solidcraft::Bodies::read(&bytes).map_err(|e| e.to_string())?;
    drop(bytes);
    let Some(selection) = a.get("selection") else {
        let items: Vec<_> = catalog
            .items()
            .iter()
            .map(|item| {
                json!({
                    "id": item.id, "body": item.body, "component": item.component,
                    "occurrence": item.occurrence, "label": item.label, "transform": item.transform
                })
            })
            .collect();
        return Ok(json!({ "sha256": digest, "items": items }));
    };

    let rows = selection.as_array().ok_or("selection must be an array")?;
    if rows.len() > catalog.items().len() {
        return Err("selection exceeds the number of listed bodies".into());
    }
    let mut ids = Vec::new();
    let mut names = std::collections::HashSet::new();
    let mut models = Vec::new();
    for row in rows {
        let item = row
            .as_object()
            .filter(|o| o.len() == 2)
            .ok_or("each selection needs only id and name")?;
        let id = row["id"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("invalid body id")?;
        let name = req_str(item, "name")?;
        if name.len() > 256 || name.chars().any(char::is_control) || !names.insert(name) {
            return Err(
                "model names must be distinct, free of control characters and at most 256 bytes"
                    .into(),
            );
        }
        let name = crate::commands::duplicate_model::checked_name(env.session.world(), name)
            .map_err(super::super::setup_tools::cmd_err)?;
        ids.push(id);
        models.push((id, name));
    }

    // Nothing touches the session until the entire selection has meshed.
    // File-wide updates cannot distinguish instances, so never attach a link.
    let snapshots = catalog
        .selected(&ids, import::MAX_FACETS, import::step::CHORD_CAP)
        .map_err(|e| e.to_string())?;
    let mut commands: Vec<Box<dyn Command>> = Vec::new();
    let mut result = Vec::new();
    for ((id, name), part) in models.into_iter().zip(snapshots) {
        result.push(
            json!({ "id": id, "name": name, "facets": part.mesh.len(), "notes": part.notes }),
        );
        commands.push(Box::new(
            ImportModel::from_mesh(&name, part.mesh).with_source_faces(part.faces),
        ));
    }
    env.session
        .execute(BatchCommand::new("Import SolidCraft bodies", commands));
    Ok(json!({ "linked": false, "models": result }))
}
