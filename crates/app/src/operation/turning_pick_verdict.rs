//! Name the turning pick whose incoming or outgoing moves hit stock or steel.
//! Provenance: the document's existing tool and workholding verdicts.

use std::borrow::Cow;

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::Triangle;
use crate::path_picks::PickRole;
use crate::turning::profile::Frame;
use crate::verify::Warning;

use super::OpParams;

fn axial(path: &Toolpath, i: usize, f: &Frame) -> bool {
    let m = &path.moves[i];
    let (s0, r0) = f.sr(m.from);
    let (s1, r1) = f.sr(m.to);
    (r0 - r1).abs() <= 1e-9 && (s0 - s1).abs() > 1e-9
}

/// A split of a native rapid must clear exactly as that rapid did and gets
/// no credit for removing stock. The selected exit always comes from the
/// native retract, radial or axial. On entry only the centred axial feed is
/// a split rapid; the radial plunge cuts, as do the native wall feeds.
pub(super) fn boring_rapids<'a>(params: &OpParams, path: &'a Toolpath, f: &Frame) -> Cow<'a, Toolpath> {
    let mut proof = Cow::Borrowed(path);
    let OpParams::BoringTurning { picks, .. } = params else {
        return proof;
    };
    for role in [PickRole::Start, PickRole::Exit] {
        if picks.first(role).is_none() {
            continue;
        }
        let mut moves = path.moves.iter();
        let i = match role {
            PickRole::Start => moves.position(|m| m.kind == MoveKind::Feed),
            PickRole::Exit => moves.rposition(|m| m.kind == MoveKind::Feed),
        };
        if let Some(i) = i.filter(|&i| {
            let m = path.moves[i];
            role == PickRole::Exit || (f.sr(m.from).1 - f.sr(m.to).1).abs() <= 1e-9
        }) {
            proof.to_mut().moves[i].kind = MoveKind::Rapid;
        }
    }
    proof
}

pub(super) fn picks(params: &OpParams) -> Option<&crate::path_picks::PathPicks> {
    match params {
        OpParams::Part { picks, .. } | OpParams::FormTurning { picks, .. } | OpParams::BoringTurning { picks, .. }
            if !picks.is_empty() =>
        {
            Some(picks)
        }
        _ => None,
    }
}

/// Inclusive boundaries of the selected approach and withdrawal in the
/// final move list. Native intermediate cuts keep their original verdict.
pub(crate) struct Links {
    start_end: Option<usize>,
    exit_begin: Option<usize>,
}

impl Links {
    pub(super) fn of(params: &OpParams, path: &Toolpath, frame: &Frame) -> Option<Self> {
        let picks = picks(params)?;
        let first = path.moves.iter().position(|m| m.kind == MoveKind::Feed)?;
        let last = path.moves.iter().rposition(|m| m.kind == MoveKind::Feed)?;
        let exterior = !matches!(params, OpParams::BoringTurning { .. });
        let start_end = (!picks.start.is_empty()).then(|| first + usize::from(exterior && axial(path, first, frame)));
        let exit_begin = (!picks.exit.is_empty()).then(|| last.saturating_sub(usize::from(axial(path, last, frame))));
        Some(Self { start_end, exit_begin })
    }

    pub(crate) fn role(&self, at: usize) -> Option<PickRole> {
        if self.start_end.is_some_and(|end| at <= end) {
            Some(PickRole::Start)
        } else if self.exit_begin.is_some_and(|begin| at >= begin) {
            Some(PickRole::Exit)
        } else {
            None
        }
    }
}

pub(crate) fn fixture_pick_links(
    world: &flecs_ecs::prelude::World,
    op: &crate::schema::Operation,
    path: &Toolpath,
) -> Option<Links> {
    picks(&op.params)?;
    let part = super::material_of(world, op.setup.as_deref(), &op.src).ok()?;
    Links::of(&op.params, path, &Frame::about(&part.facets).ok()?)
}

pub(super) fn refusal(params: &OpParams, path: &Toolpath, warnings: &[Warning], part: &[Triangle]) -> Option<String> {
    if warnings.is_empty() || picks(params).is_none() {
        return None;
    }
    let frame = Frame::about(part).ok()?;
    let links = Links::of(params, path, &frame)?;
    for warning in warnings {
        // Ignore finish measurements and whole-operation warnings even when
        // they use the first cut as their reporting location.
        match warning {
            Warning::RapidInStock { .. }
            | Warning::RapidInPart { .. }
            | Warning::Gouge { .. }
            | Warning::ShankHit { .. }
            | Warning::SweepHit { .. }
            | Warning::FixtureHit { .. }
            | Warning::HolderHit { .. }
            | Warning::AvoidHit { .. } => {}
            _ => continue,
        }
        if let Some(role) = crate::warned_moves::first_move(warning).and_then(|i| links.role(i)) {
            return Some(format!(
                "{}: the {} point has no clear tool path: {warning}",
                params.kind().info().label,
                role.word()
            ));
        }
    }
    None
}
