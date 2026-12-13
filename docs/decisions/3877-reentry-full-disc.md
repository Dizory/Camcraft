# 3877: 3D Pocket re-entry full-disc gate for non-centre-cutting tools

## Decision
Keep the conservative full-disc gate in `crates/motion/src/machining3d/reentry.rs` (`disc_into_solid`) for all tools, including non-centre-cutting tools over a cleared core.

## Rationale
- When the full tool disc is not proven cleared, preferring a clean helix or ramp entry over a straight plunge is safer and avoids plunging into unverified stock.
- No new refusals are introduced (verified in the 720-case `center_cut_law` boss probe).
- The existing pin `non_centre_cutting_restart_over_cleared_core_posts_helix_entry` in `crates/motion/src/machining3d/reentry.rs` already asserts this conservative behaviour (`re.is_some()`).
