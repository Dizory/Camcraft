//! The status word of one operation, as every MCP reply states it: the
//! generation status with the post hold (#6123) and the skipped count of
//! an incomplete path (#5942), the same as get_job. Provenance: our own
//! status rules; no HSMWorks material involved.

use crate::operation::{post_hold, status_word, OpStatus};
use crate::script::api;
use flecs_ecs::prelude::{Entity, World};
use serde_json::Value;

/// Set `row["status"]` (and `row["skipped"]` for an incomplete path) from
/// the live state of the operation `e`, whose generation status is `status`.
pub(super) fn put(world: &World, e: &Entity, status: OpStatus, row: &mut Value) {
    row["status"] = Value::from(status_word(status, &post_hold(world, e)));
    api::mark_incomplete(world, e, status, row);
}
