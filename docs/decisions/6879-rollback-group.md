## #6879 - A refused write rolls its history group back

**What was decided:** `History` gained `rollback_group`: it inverts the
commands a group executed, drops them from the undo stack, clamps the open
frames, and restores the redo stack and the saved point that `begin_group`
took aside. `begin_group` now moves the redo stack into the group frame
(`GroupFrame::redo_taken`); `commit_group` and `cancel_group` drop it, as
any executed command clears the redo stack. The MCP `post_under` runs its
change through the history as one group instead of raw `apply`/`invert`
calls on the world. The two refused grouped-write paths in the MCP
program-entry tools call `rollback_group` instead of `commit_group` +
`undo`. A command that refuses its inverse (`undo_refusal`) stops the
rollback: the commands stay on the undo stack as separate steps, the
refusal is logged, and the taken redo stack stays dropped. A wrong inverse
is never forced.

**Why:** A refused grouped edit folded its half-done commands and undid
them, which put the half group on the redo stack. MCP `redo` then
re-applied the first command without its after-action, and the old redo
entries were lost. `post_under` changed the world outside `commands/` with
raw `apply`/`invert` calls that are correct only when the inverse is
exact. The rollback leaves the document and both stacks as they were,
which the issue's Done means requires, and it keeps the post path inside
`commands/`.

**Considered and dropped:** Building the second command before the first
runs is impossible: the suppressed command captures the entry state after
the action runs, and the after-action command needs the created operation.
A closure API (`try_scoped`) over the group was dropped because the post
path needs `&mut Env` inside the unit, and a closure over the borrowed
history cannot hold it. Cloning the redo stack at `begin_group` is
impossible: history entries hold `Box<dyn Command>`, which is not `Clone`;
the take-aside moves the stack instead, and it costs nothing.

**Cost to change:** Callers that want the old fold-and-undo behavior can
still get it with `commit_group` + `undo`. The take-aside in `begin_group`
is a `mem::take` of a `Vec`, so other group users (AI chat turns, the hole
pattern operation, the UI) pay nothing. Removing `rollback_group` again
would break the three refusal paths that pin it.