//! Final SolidCraft bodies and their direct placements (#10105).
//! Provenance: SolidCraft's published Apache-2.0 sources, `crates/doc/src/assembly.rs`,
//! `document.rs` (body ownership and offsets), `occurrence_tree.rs` and `eval.rs` (world state).

mod visibility;

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use serde_json::Value;
use solidcore::kernel::CancelToken;

use super::{
    DesignMetadata, MAX_COORD_MM, SolidcraftImport, build_import, cache, check_size, read_input,
    refused, timed_out, with_kernel,
};
use crate::KernelError;
use crate::solidcore_impl::SolidcoreKernel;

type Matrix = [[f64; 4]; 4];

const IDENTITY: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Maximum final bodies and placed rows, including repeated instances.
const MAX_ITEMS: usize = 10_000;
/// Keep text carried by rows bounded independently of placement expansion.
const MAX_LABEL_BYTES: usize = 1024;

/// A final body at one placement, in stable cache-body and occurrence order.
#[derive(Clone, Debug)]
pub struct BodyItem {
    /// Zero-based row within the catalog snapshot.
    pub id: usize,
    pub body: String,
    /// The non-root occurrence ID.
    pub occurrence: Option<u64>,
    pub component: u64,
    /// Occurrence name, empty for root.
    pub label: String,
    /// Hidden by the saved SolidCraft browser state. The body remains selectable.
    pub hidden: bool,
    /// Column-major rigid placement, with translation in millimetres.
    pub transform: [[f64; 4]; 4],
    /// Model-body index, shared by repeated placements of the same definition.
    pub definition: usize,
}

/// A checked SolidCraft format-10 model cache and the bodies it places. Exact
/// geometry is decoded on demand, in definition coordinates.
#[derive(Debug)]
pub struct Catalog {
    design: DesignMetadata,
    manifest: Value,
    payload: Vec<u8>,
    items: Vec<BodyItem>,
    slices: HashMap<usize, Range<usize>>,
}

impl Catalog {
    pub fn read(bytes: &[u8], stop: &CancelToken) -> Result<Self, KernelError> {
        check_size(bytes)?;
        check_cancelled(stop)?;
        let super::Input {
            document,
            manifest,
            payload,
        } = read_input(bytes, stop)?;
        if cache::text(&manifest, "format") != super::NAMES_FORMAT {
            return Err(refused(
                "a body catalog requires SolidCraft model cache format 10",
            ));
        }
        // The design name is included in the notes of every selected row.
        if cache::text(&document, "name").len() > MAX_LABEL_BYTES {
            return Err(refused("oversized SolidCraft design name"));
        }
        let ranges = cache::ranges(&manifest, &payload)?;
        let table = cache::body_table(&manifest)?;
        let (bodies, runs) = cache::final_runs(&manifest)?;
        let assembly = Assembly::read(&document, stop)?;
        let mut items = Vec::new();
        let mut slices = HashMap::new();
        for run in runs {
            check_cancelled(stop)?;
            if run.as_array().is_none_or(|fields| fields.len() != 2) {
                return Err(refused("model cache: a body run must have two counts"));
            }
            let definitions = cache::body_run(run, bodies.len())?;
            if definitions.is_empty() || definitions.len() > MAX_ITEMS.saturating_sub(slices.len())
            {
                return Err(refused(
                    "model cache: empty body run or too many final bodies",
                ));
            }
            for definition in definitions {
                check_cancelled(stop)?;
                let body = &bodies[definition];
                let range = cache::body_range(body, table, &ranges, false)?;
                let bytes = payload
                    .get(range.clone())
                    .ok_or_else(|| refused("model cache: body slice missing"))?;
                cache::check_body_tag(bytes)?;
                if slices.insert(definition, range).is_some() {
                    return Err(refused("model cache: a final body is listed twice"));
                }
                assembly.add_items(body, definition, &mut items)?;
            }
        }
        check_cancelled(stop)?;
        if items.is_empty() {
            return Err(refused("the design's final state holds no body"));
        }
        visibility::mark_hidden(&document, &mut items, stop)?;
        Ok(Self {
            design: DesignMetadata::read(&document),
            manifest,
            payload,
            items,
            slices,
        })
    }

    pub fn items(&self) -> &[BodyItem] {
        &self.items
    }

    pub fn decode(
        &self,
        k: &mut SolidcoreKernel,
        id: usize,
        stop: &CancelToken,
    ) -> Result<SolidcraftImport, KernelError> {
        let item = self
            .items
            .get(id)
            .ok_or_else(|| refused(format!("SolidCraft body catalog row {id} is out of range")))?;
        with_kernel(k, stop, |k| {
            check_cancelled(stop)?;
            let body = self.manifest["model"]["model_bodies"]
                .get(item.definition)
                .ok_or_else(|| refused("model cache: model body missing"))?;
            let bytes = self
                .slices
                .get(&item.definition)
                .and_then(|range| self.payload.get(range.clone()))
                .ok_or_else(|| refused("model cache: body slice missing"))?;
            let decoded = cache::decode(body, bytes)?;
            build_import(k, &self.design, &self.manifest, decoded, stop)
        })
    }
}

fn check_cancelled(stop: &CancelToken) -> Result<(), KernelError> {
    if stop.is_cancelled() {
        return Err(timed_out("reading the SolidCraft body catalog"));
    }
    Ok(())
}

struct Occurrence<'a> {
    id: u64,
    label: &'a str,
    transform: Matrix,
}

struct Assembly<'a> {
    components: HashSet<u64>,
    occurrences: HashMap<u64, Vec<Occurrence<'a>>>,
    feature_owners: HashMap<u64, u64>,
}

impl<'a> Assembly<'a> {
    fn read(document: &'a Value, stop: &CancelToken) -> Result<Self, KernelError> {
        for field in ["body_offsets", "body_components"] {
            if let Some(value) = document.get(field)
                && value.as_object().is_none_or(|entries| !entries.is_empty())
            {
                return Err(refused(
                    "legacy SolidCraft body ownership or offsets are not supported",
                ));
            }
        }
        let mut components = HashSet::from([0]);
        for component in entries(document, "components")? {
            check_cancelled(stop)?;
            if default_root(component, "parent")? != 0 {
                return Err(refused("nested SolidCraft components are not supported"));
            }
            if !components.insert(id(component, "id")?) {
                return Err(refused("duplicate SolidCraft component ID"));
            }
        }

        let mut feature_owners = HashMap::new();
        for feature in entries(document, "features")? {
            check_cancelled(stop)?;
            // Pattern copies remain in the document after suppression or rollback.
            if cache::text(feature, "type") == "pattern"
                && feature
                    .get("occurrences")
                    .is_some_and(|ids| ids.as_array().is_none_or(|ids| !ids.is_empty()))
            {
                return Err(refused(
                    "patterned SolidCraft occurrences are not supported",
                ));
            }
            let owner = default_root(feature, "component")?;
            if feature_owners.insert(id(feature, "id")?, owner).is_some() {
                return Err(refused("duplicate SolidCraft feature ID"));
            }
        }

        let mut occurrence_ids = HashSet::new();
        let mut occurrences: HashMap<_, Vec<_>> = HashMap::new();
        for occurrence in entries(document, "occurrences")? {
            check_cancelled(stop)?;
            let occurrence_id = id(occurrence, "id")?;
            if occurrence_id == 0 || !occurrence_ids.insert(occurrence_id) {
                return Err(refused("invalid or duplicate SolidCraft occurrence ID"));
            }
            if default_root(occurrence, "parent")? != 0 {
                return Err(refused("nested SolidCraft occurrences are not supported"));
            }
            let component = id(occurrence, "component")?;
            if component == 0 || !components.contains(&component) {
                return Err(refused(format!(
                    "SolidCraft occurrence {occurrence_id} names an invalid component {component}"
                )));
            }
            let label = label(occurrence, "name")?;
            let transform = match occurrence.get("transform") {
                Some(value) => placement(value).ok_or_else(|| refused(format!(
                    "SolidCraft occurrence {occurrence_id} has a malformed or non-rigid transform"
                )))?,
                None => IDENTITY,
            };
            occurrences.entry(component).or_default().push(Occurrence {
                id: occurrence_id,
                label,
                transform,
            });
        }
        Ok(Self {
            components,
            occurrences,
            feature_owners,
        })
    }

    fn add_items(
        &self,
        body: &Value,
        definition: usize,
        items: &mut Vec<BodyItem>,
    ) -> Result<(), KernelError> {
        let name = label(body, "name")?;
        let cached_owner = id(body, "component")?;
        let source = id(body, "feature")?;
        let feature_owner = self.feature_owners.get(&source).copied().ok_or_else(|| {
            refused(format!(
                "SolidCraft body '{name}' names missing feature {source}"
            ))
        })?;
        let transferred = match body.get("transferred") {
            Some(value) => value
                .as_bool()
                .ok_or_else(|| refused("model cache: invalid transferred flag"))?,
            None => false,
        };
        let has_source = match body.get("source_name") {
            Some(value) if value.is_string() => true,
            Some(_) => return Err(refused("model cache: invalid source body name")),
            None => false,
        };
        let component = if transferred || has_source {
            cached_owner
        } else {
            feature_owner
        };
        if !self.components.contains(&component) || !self.components.contains(&cached_owner) {
            return Err(refused(format!(
                "SolidCraft body '{name}' names a missing owning component"
            )));
        }
        let placements = if component == 0 {
            &[][..]
        } else {
            self.occurrences
                .get(&component)
                .map(Vec::as_slice)
                .ok_or_else(|| {
                    refused(format!(
                        "SolidCraft body '{name}' has no occurrence for component {component}"
                    ))
                })?
        };
        if placements.len().max(1) > MAX_ITEMS.saturating_sub(items.len()) {
            return Err(refused(format!(
                "the SolidCraft body catalog exceeds {MAX_ITEMS} placed bodies"
            )));
        }
        let make_item = |id, occurrence: Option<&Occurrence<'_>>| BodyItem {
            id,
            body: name.to_owned(),
            occurrence: occurrence.map(|o| o.id),
            component,
            label: occurrence.map(|o| o.label).unwrap_or_default().to_owned(),
            hidden: false,
            transform: occurrence.map_or(IDENTITY, |o| o.transform),
            definition,
        };
        if component == 0 {
            items.push(make_item(items.len(), None));
        } else {
            let first = items.len();
            items.extend(
                placements
                    .iter()
                    .enumerate()
                    .map(|(i, placed)| make_item(first + i, Some(placed))),
            );
        }
        Ok(())
    }
}

fn entries<'a>(document: &'a Value, field: &str) -> Result<&'a [Value], KernelError> {
    match document.get(field) {
        None => Ok(&[]),
        Some(_) => Ok(cache::list(document, field, MAX_ITEMS)?),
    }
}

fn id(value: &Value, field: &str) -> Result<u64, KernelError> {
    value
        .get(field)
        .and_then(Value::as_u64)
        .ok_or_else(|| refused(format!("SolidCraft record has no valid '{field}' ID")))
}

fn default_root(value: &Value, field: &str) -> Result<u64, KernelError> {
    match value.get(field) {
        None => Ok(0),
        Some(_) => id(value, field),
    }
}

fn label<'a>(value: &'a Value, field: &str) -> Result<&'a str, KernelError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|s| s.len() <= MAX_LABEL_BYTES)
        .ok_or_else(|| {
            refused(format!(
                "SolidCraft record has missing or oversized '{field}' text"
            ))
        })
}

fn placement(value: &Value) -> Option<Matrix> {
    let columns = value.as_array().filter(|v| v.len() == 4)?;
    let mut m = IDENTITY;
    for (column, stored) in m.iter_mut().zip(columns) {
        let stored = stored.as_array().filter(|v| v.len() == 4)?;
        for (number, raw) in column.iter_mut().zip(stored) {
            *number = raw.as_f64().filter(|n| n.is_finite())?;
        }
    }
    let [x, y, z, t] = m;
    let dot = |a: [f64; 4], b: [f64; 4]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
    let cross = [
        x[1] * y[2] - x[2] * y[1],
        x[2] * y[0] - x[0] * y[2],
        x[0] * y[1] - x[1] * y[0],
        0.0,
    ];
    let axes = [x, y, z];
    (axes
        .iter()
        .all(|axis| (dot(*axis, *axis) - 1.0).abs() < 1e-6 && axis[3].abs() < 1e-9)
        && dot(x, y).abs() < 1e-6
        && dot(x, z).abs() < 1e-6
        && dot(y, z).abs() < 1e-6
        && dot(cross, z) > 0.0
        && t[..3].iter().all(|n| n.abs() <= MAX_COORD_MM)
        && (t[3] - 1.0).abs() < 1e-9)
        .then_some(m)
}
