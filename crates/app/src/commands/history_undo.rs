//! Undo/redo execution and refusal checks for [`History`].

use flecs_ecs::prelude::World;

use super::History;

impl History {
    pub fn undo(&mut self, world: &World) -> bool {
        self.try_undo(world).unwrap_or(false)
    }

    /// Check a contiguous undo before any step changes the document.
    #[must_use]
    pub fn undo_refusal(&self, steps: usize) -> Option<&'static str> {
        self.done.iter().rev().take(steps).find_map(|entry| entry.command.undo_refusal())
    }

    /// Attempt one inverse, leaving both stacks intact on refusal.
    pub fn try_undo(&mut self, world: &World) -> Result<bool, &'static str> {
        if let Some(why) = self.undo_refusal(1) {
            return Err(why);
        }
        match self.done.pop() {
            Some(command) => {
                tracing::debug!("undo");
                command.command.invert(world);
                self.redo.push(command);
                for frame in &mut self.groups {
                    frame.start_len = frame.start_len.min(self.done.len());
                }
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn redo(&mut self, world: &World) -> bool {
        match self.redo.pop() {
            Some(command) => {
                command.command.apply(world);
                self.done.push(command);
                true
            }
            None => false,
        }
    }

    /// Refuse a group (#6879): undo the commands it executed and put the
    /// stacks back. Inverts the group's commands in reverse order, drops
    /// them from `done`, clamps the open frames, and restores the redo stack
    /// and the saved point that [`History::begin_group`] took aside. A
    /// refused write leaves the document and both stacks as they were.
    ///
    /// Returns `false` when no group is open. When a command of the group
    /// refuses its inverse (`undo_refusal`), the commands stay on `done` as
    /// separate steps, the taken redo stack stays dropped, and the refusal is
    /// logged: a wrong inverse is never forced.
    pub fn rollback_group(&mut self, world: &World) -> bool {
        let Some(frame) = self.groups.pop() else {
            return false;
        };
        let start = frame.start_len.min(self.done.len());
        if let Some(why) = self.done[start..].iter().rev().find_map(|entry| entry.command.undo_refusal()) {
            tracing::warn!(
                why,
                label = %frame.label,
                "rollback_group: a command refuses its inverse; its group stays on the undo stack"
            );
            return true;
        }
        tracing::debug!(label = %frame.label, count = self.done.len() - start, "rollback_group");
        for entry in self.done[start..].iter().rev() {
            entry.command.invert(world);
        }
        self.done.truncate(start);
        for f in &mut self.groups {
            f.start_len = f.start_len.min(self.done.len());
        }
        self.redo = frame.redo_taken;
        self.saved = frame.saved_taken;
        true
    }
}
