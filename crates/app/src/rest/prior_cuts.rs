//! #7511: the cuts of the setup's earlier operations that Rotary Flow's
//! stepdown may read as air, and the digest of everything that reading
//! depends on.
//!
//! One list serves both: [`prior_cuts`] hands the kernel the moves,
//! [`stepdown_digest`] puts each of those operations into the reader's
//! stamp. So an earlier operation that is edited and generated again, put
//! in another place, suppressed, or given a tool of another cutting
//! length makes the reader Stale, and the post refuses a Stale operation.
//! An earlier operation that is edited and NOT generated again is Stale
//! itself, and the post refuses it. One that was never generated has no
//! path, so nothing of it is read as cut.
//!
//! What may be read is kept narrow. In doubt the stock stands and the
//! stepdown cuts the air, as it did before:
//!
//! - milling operations of the same setup only (no hole cycle, no lathe
//!   work, no part held in the spindle);
//! - a solid end mill, bull nose or ball nose: its cutting part is a
//!   convex body of the stated radius, corner and flute length. An
//!   indexable cutter has a lead angle and seats, so it is not read;
//! - not a suppressed operation, and not one with a compensated stretch:
//!   the operator's register moves that wall;
//! - no operation of a pattern folder, on either side: the post writes
//!   the folder's copies at other places, and copy 1 can be off.
//!
//! Provenance: our own design over `ahead`'s walk; no vendor material.

use std::hash::Hasher;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::{ahead_of, digest_of, Ahead};
use crate::model;
use crate::multiaxis::PriorCut;
use crate::operation::{OpParams, OpType, Section};
use crate::tools::{Tool, ToolKind};

/// Whether an operation reads the cuts ahead of it as air: Rotary Flow
/// with a stepdown.
fn reads(params: &OpParams) -> bool {
    matches!(params, OpParams::RotaryFlow { stepdown: Some(_), .. })
}

/// The operations ahead of `name` whose cut may be read, in program
/// order, each with its tool.
fn credited(world: &World, name: &str, setup: Option<&str>, with_moves: bool) -> Vec<(Ahead, Tool)> {
    let patterned = |op: &str| crate::pattern_folder::folder_of_member(world, op).is_some();
    if crate::part_in_spindle::of(world, setup).is_some() || patterned(name) {
        return Vec::new();
    }
    ahead_of(world, name, setup, with_moves)
        .into_iter()
        .filter(|a| a.cut && a.lift == 0.0 && a.nose.is_none() && !patterned(&a.name))
        .filter(|a| a.kind != OpType::Drill && matches!(a.kind.info().section, Section::Mill2D | Section::Mill3D | Section::MultiAxis))
        .filter_map(|a| {
            let e = model::find_by_name(world, &a.name)?;
            let op = model::operation_of(world, &e).filter(|op| !op.suppressed)?;
            let plain = e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| t.path.comps.is_empty());
            let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t))?;
            let solid = tool.indexable.is_none() && matches!(tool.kind, ToolKind::EndMill | ToolKind::BullNose | ToolKind::BallNose);
            (plain == Some(true) && solid).then_some((a, tool))
        })
        .collect()
}

/// The corner radius the reading takes: a ball's whole radius, else the
/// larger of the two the tool states.
fn corner_of(a: &Ahead, tool: &Tool) -> f64 {
    if a.ball { a.radius } else { a.corner.unwrap_or(0.0).max(tool.corner_r) }
}

/// What the setup's earlier operations cut, for an operation of `params`
/// that reads it; empty for every other one.
#[must_use]
pub fn prior_cuts(world: &World, name: &str, setup: Option<&str>, params: &OpParams) -> Vec<PriorCut> {
    if !reads(params) {
        return Vec::new();
    }
    credited(world, name, setup, true)
        .into_iter()
        .map(|(a, tool)| PriorCut { corner: corner_of(&a, &tool), radius: a.radius, flute_len: tool.flute_len, moves: a.moves })
        .collect()
}

/// The program-ahead term of the stamp of an operation of `params`:
/// [`super::super::prior_digest`], and for a reader of [`prior_cuts`] also
/// each operation it reads with the tool numbers it reads. An operation
/// that reads none keeps its term.
#[must_use]
pub fn stepdown_digest(world: &World, name: &str, setup: Option<&str>, params: &OpParams) -> Option<u64> {
    let whole = super::super::prior_digest(world, name, setup);
    if !reads(params) {
        return whole;
    }
    let read = credited(world, name, setup, false);
    if read.is_empty() {
        return whole;
    }
    let mut h = std::hash::DefaultHasher::new();
    h.write(b"rotary-flow-prior-cuts-7511");
    h.write_u64(whole.unwrap_or_default());
    for (a, tool) in read {
        for x in [corner_of(&a, &tool), tool.flute_len] {
            h.write_u64(x.to_bits());
        }
        h.write_u64(digest_of(&[a]));
    }
    Some(h.finish())
}
