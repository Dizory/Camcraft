//! The Rotary Parallel run choice (#7472, slice 2): the op's stock to
//! leave and radial stepdown read into the kernel's numbers, and the
//! one kernel entry that posts moves - the radial ladder
//! (`multiaxis::rotary_parallel_ladder`) when a stepdown is stated, else
//! the one pass at full depth (`multiaxis::rotary_parallel_leave`)
//! exactly as before the stepdown existed. The generate arm in
//! `generate.rs` calls [`run`] inside its `guard_posed` closure, so the
//! params the centre-cut guard hands back reach whichever entry runs.
//!
//! Provenance: our own wiring of the #7472 kernel to the operation
//! layer, in the shape of `rotary_guided_arm.rs`; no vendor material
//! consulted.

use super::*;

/// The op's stock to leave and its ladder: `None` when no stepdown is
/// stated (and for Rotary Contour, which has neither).
pub(super) fn ladder_of(params: &OpParams) -> (f64, Option<crate::multiaxis::Ladder>) {
    match params {
        OpParams::RotaryParallel { stock_to_leave, stepdown, max_passes, .. } => (
            *stock_to_leave,
            stepdown.map(|stepdown| crate::multiaxis::Ladder { stepdown, max_passes: *max_passes }),
        ),
        _ => (0.0, None),
    }
}

/// The Rotary Parallel kernel run: the radial levels from the stock's
/// skin down, skipping its air, when `ladder` is stated; else the one
/// pass at full depth over the grown ball (#7409; leave 0 is the kind
/// as it was). A ladder that cannot run is refused by name by the
/// kernel - never a fall back to the one pass.
pub(super) fn run(
    job: &crate::multiaxis::ParallelJob<'_>,
    ladder: Option<&crate::multiaxis::Ladder>,
) -> Result<crate::cl::Toolpath, GenError> {
    match ladder {
        Some(l) => crate::multiaxis::rotary_parallel_ladder(job, l),
        None => crate::multiaxis::rotary_parallel_leave(
            job.facets, job.stock, job.picked, job.ax, job.p, job.c, job.radial, job.leave,
        ),
    }
}
