//! Saved browser visibility for a catalog of direct SolidCraft placements (#10107).
//! Provenance: SolidCraft's published Apache-2.0 sources, Document::visibility and
//! BrowserGroup (document.rs), WorldNames (assembly.rs) and Session::body_visible
//! (occurrences.rs). Visibility marks an item without excluding it from import.

use std::collections::{HashMap, HashSet};

use serde_json::Value;
use solidcore::kernel::CancelToken;

use super::{BodyItem, check_cancelled};
use crate::KernelError;

pub(super) fn mark_hidden(
    document: &Value,
    items: &mut [BodyItem],
    stop: &CancelToken,
) -> Result<(), KernelError> {
    let visibility = &document["visibility"];
    let body_names: HashSet<_> = strings(&visibility["hidden_bodies"]).collect();
    let folders: HashSet<_> = strings(&visibility["hidden_folders"]).collect();
    let mut hidden_occurrences = HashSet::new();
    let mut all_occurrences_hidden = false;
    for path in array(&visibility["hidden_occurrences"])
        .iter()
        .filter_map(Value::as_array)
    {
        check_cancelled(stop)?;
        match path.as_slice() {
            [] => all_occurrences_hidden = true,
            [id] => hidden_occurrences.extend(id.as_u64()),
            // Catalog supports direct placements only.
            _ => {}
        }
    }
    if body_names.is_empty()
        && folders.is_empty()
        && hidden_occurrences.is_empty()
        && !all_occurrences_hidden
    {
        return Ok(());
    }
    let names = WorldNames::of(document, items);
    let groups = Groups::of(document, &folders, stop)?;
    let mut hidden = Vec::with_capacity(items.len());
    for item in items.iter() {
        check_cancelled(stop)?;
        let occurrence_hidden = item
            .occurrence
            .is_some_and(|id| all_occurrences_hidden || hidden_occurrences.contains(&id));
        hidden.push(
            occurrence_hidden
                || (!body_names.is_empty() && body_names.contains(names.name(item).as_str()))
                || (!folders.is_empty() && groups.hides(&folders, item)),
        );
    }
    for (item, hidden) in items.iter_mut().zip(hidden) {
        item.hidden = hidden;
    }
    Ok(())
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    array(value).iter().filter_map(Value::as_str)
}

struct WorldNames<'a, 'b> {
    first: HashMap<u64, u64>,
    count: HashMap<(u64, &'a str), usize>,
    bodies: HashSet<&'b str>,
    reserved: bool,
}

impl<'a, 'b> WorldNames<'a, 'b> {
    fn of(document: &'a Value, items: &'b [BodyItem]) -> Self {
        let mut first = HashMap::new();
        let mut count = HashMap::new();
        let mut reserved = false;
        for occurrence in array(&document["occurrences"]) {
            if let (Some(component), Some(id), Some(label)) = (
                occurrence["component"].as_u64(),
                occurrence["id"].as_u64(),
                occurrence["name"].as_str(),
            ) {
                first.entry(component).or_insert(id);
                *count.entry((component, label)).or_default() += 1;
                reserved |= label.contains('/') || label.contains("@occ[");
            }
        }
        reserved |= items.iter().any(|item| item.body.contains("@occ["));
        let bodies = items.iter().map(|item| item.body.as_str()).collect();
        Self {
            first,
            count,
            bodies,
            reserved,
        }
    }

    /// SolidCraft names a definition's first copy as the body itself. Later
    /// copies get the placement label, or a quoted name plus an occurrence
    /// ID if that label could alias a different body or placement.
    fn name(&self, item: &BodyItem) -> String {
        let Some(id) = item.occurrence else {
            return item.body.clone();
        };
        if self.first.get(&item.component) == Some(&id) {
            return item.body.clone();
        }
        let candidate = format!("{} ({})", item.body, item.label);
        let ambiguous = self
            .count
            .get(&(item.component, item.label.as_str()))
            .is_some_and(|n| *n > 1);
        if !ambiguous && !self.reserved && !self.bodies.contains(candidate.as_str()) {
            return candidate;
        }
        let encoded = serde_json::to_string(&item.body).unwrap_or_else(|_| item.body.clone());
        let mut key = format!("{encoded}@occ[{id}]");
        while self.bodies.contains(key.as_str()) {
            key.push('#');
        }
        key
    }
}

/// Browser group membership is authored in definition coordinates. The
/// visibility of a group is saved separately for each placement of that definition.
#[derive(Default)]
struct Groups<'a> {
    by_body: HashMap<(u64, &'a str), Vec<u64>>,
    parents: HashMap<u64, u64>,
}

impl<'a> Groups<'a> {
    fn of(
        document: &'a Value,
        folders: &HashSet<&str>,
        stop: &CancelToken,
    ) -> Result<Self, KernelError> {
        let mut result = Self::default();
        if !folders.iter().any(|key| key.contains("/g")) {
            return Ok(result);
        }
        for group in array(&document["browser_groups"]) {
            check_cancelled(stop)?;
            let Some(id) = group["id"].as_u64() else {
                continue;
            };
            if let Some(parent) = group["parent"].as_u64() {
                result.parents.insert(id, parent);
            }
            if group["folder"].as_str() == Some("bodies") {
                let component = group["component"].as_u64().unwrap_or(0);
                for name in strings(&group["items"]) {
                    check_cancelled(stop)?;
                    result
                        .by_body
                        .entry((component, name))
                        .or_default()
                        .push(id);
                }
            }
        }
        Ok(result)
    }

    fn hides(&self, folders: &HashSet<&str>, item: &BodyItem) -> bool {
        let scope = item
            .occurrence
            .map_or_else(|| "c0".to_owned(), |id| format!("o:{id}"));
        if folders.contains(format!("{scope}/bodies").as_str()) {
            return true;
        }
        self.by_body
            .get(&(item.component, item.body.as_str()))
            .into_iter()
            .flatten()
            .any(|id| {
                // Same maximum number of ancestors as SolidCraft's browser.
                std::iter::successors(Some(*id), |id| self.parents.get(id).copied())
                    .take(9)
                    .any(|id| folders.contains(format!("{scope}/g{id}").as_str()))
            })
    }
}
