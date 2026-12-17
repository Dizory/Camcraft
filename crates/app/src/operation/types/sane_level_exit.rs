//! The level-end lead-out's door (#7479 slice B): the arc at each level's
//! end is read by the Rotary Offset wrap ladder only; set on any other
//! kind it would be a silently dropped choice, so it is refused by name.
//! Its own file keeps `sane.rs` to a one-line dispatch.
//!
//! Provenance: our own parameter law (#7479); no vendor material.

use super::params::OpParams;

/// The refusal of the level-end arc on a kind that does not read it.
pub const LEVEL_EXIT_ROTARY_OFFSET_ONLY: &str =
    "the lead-out arc at each level end is read by Rotary Offset only so far - set Level end to Straight lift for this operation kind";

/// The level-end arc asked on a kind other than Rotary Offset.
pub(super) fn elsewhere(p: &OpParams) -> bool {
    !matches!(p, OpParams::RotaryOffset { .. }) && p.links().is_some_and(|l| l.approach.level_exit_arc)
}
