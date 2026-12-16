//! The marks the program declares (#1595): the program sim credits an
//! Engrave's or a Trace's cut into the finished part only as the mark
//! its OWN operation carries a law for - its cutter's sweep, no deeper
//! than the operation's mark budget (`operation::mark_law`), and only on
//! the part(s) the operation marks (#1627: its source entities for a
//! part source; every setup part for a stock source, #1607). The budget
//! and target are computed here from the operation as it stands, never
//! read from a cached record, so file data cannot state a deeper mark
//! than the operation does (the #529 bound, by construction). An
//! operation on any other kind declares no mark and is judged against
//! the sharp model - stricter, never looser.
//!
//! Provenance: our own wiring of this repo's mark law onto the sim
//! crate's `credit_marks`. No vendor material consulted.

use super::Planned;
use crate::stock_sim::{Mark, SimOp};

/// The marks the program declares, in the frame the verdict is read in.
/// Every op's when one frame holds the whole program. When the program
/// spans setups, an op still declares its mark here when it runs in the
/// verdict frame, or when it holds the part the same way (#7130): a
/// datum copy keeps the earlier cut in this frame's coordinates (the
/// clip, or an identity carry), so the mark allowance holds as it does
/// in one setup. A setup that holds the part differently is credited
/// only while the verdict is still in its own frame (`carry::judge`);
/// its moves are not this frame's.
pub(super) fn program_marks<'a>(
    world: &flecs_ecs::prelude::World,
    planned: &'a [Planned],
    spanned: bool,
    frame: &Option<String>,
) -> Vec<Mark<'a>> {
    planned
        .iter()
        .filter(|p| mark_in_verdict_frame(world, p.setup.as_deref(), spanned, frame))
        .filter_map(|p| {
            let mark = p.mark.as_ref()?;
            Some(Mark {
                op: SimOp {
                    moves: &p.moves,
                    radius: p.radius,
                    ball: p.ball,
                    cone: p.cone,
                    corner: p.corner,
                },
                budget: mark.budget,
                target: mark.target.as_deref(),
            })
        })
        .collect()
}

/// Whether `declared`'s mark is read in `frame`. A program that never
/// changes setup reads every mark. A spanned program reads a mark from
/// another setup only when that setup holds the part the same way, so
/// the sweep is in this frame's coordinates (#7130).
fn mark_in_verdict_frame(
    world: &flecs_ecs::prelude::World,
    declared: Option<&str>,
    spanned: bool,
    frame: &Option<String>,
) -> bool {
    if !spanned {
        return true;
    }
    let op = crate::setup::effective(world, declared);
    if op == *frame {
        return true;
    }
    match (op.as_deref(), frame.as_deref()) {
        (Some(a), Some(b)) => crate::setup_stock::same_hold(world, a, b),
        _ => false,
    }
}
