//! #6878: the spindle hold rides the `ChangeTool` edit command. A tool
//! edit that states a speed above the mounted machine's spindle maximum
//! lands at that maximum, and the note says so - so the GUI and the MCP
//! `edit_tool` store the same speed for the same input on the same
//! machine, and a held speed is never silent.
//! Provenance: our own rule; a machine states its spindle maximum in its
//! machine file (machine-tool handbooks).

use flecs_ecs::prelude::World;

use super::ChangeTool;

impl ChangeTool {
    /// #6878: hold the stated speed to the mounted machine's spindle
    /// maximum. `ChangeTool::new` calls it, so every front end stores the
    /// held speed. The speed stays as stated when no machine or maximum is
    /// mounted, the value is inside the maximum, or the maximum holds no
    /// usable speed; the machine check still holds such a post.
    pub(super) fn hold(&mut self, world: &World) {
        let Some(hi) = crate::machine::of(world).1.and_then(|m| m.spindle_max) else {
            return;
        };
        let rpm = self.next.rpm;
        if !(rpm.is_finite() && hi.is_finite() && hi > 0.0 && rpm > hi) {
            return;
        }
        let top = hi.floor();
        // A maximum below 1 rpm holds no usable speed: the tool stays as stated.
        if top <= 0.0 {
            return;
        }
        self.next.rpm = top;
        self.hold = Some(format!("spindle speed {rpm:.0} rpm held to the machine's maximum {top:.0}"));
    }

    /// #6878: the hold line of this edit, for the status line and the MCP
    /// reply, when the speed was held.
    #[must_use]
    pub fn hold_note(&self) -> Option<String> {
        self.hold.clone()
    }
}