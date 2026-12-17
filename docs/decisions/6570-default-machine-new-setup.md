## #6570 - Use the default machine for a new setup

**Decided.** The app's normal setup creation uses the machine marked
**Set as default** in the Machines Library if the setup has no inherited
machine. **Create first setup** mounts it on the document, as a manual
pick would. The first setup uses the document's mount, including for
operations already in the implicit setup. **New setup** in a document
with setups mounts it on the new setup only. A datum transfer keeps the
source setup's machine and post as before, including an empty mount.

**Why.** Setup creation uses the catalogue assignment checks and the
same rules for the machine's named post. A post the user chose keeps
precedence. If the machine is missing or the assignment fails, the app
creates the setup and shows one message with the machine and the reason.
Undo removes the creation and its mount in one step. The project saves
the machine definition, so reopening and redo use the same machine even
after a default change or on a different computer.

**Dropped.** Applying the preference to open, import, datum transfer,
guided setup or automation would make those results depend on a local
setting. MCP, CLI and script creation keep their existing behavior.
Applying the default post preference is a separate decision.

**Cost to change.** A change to the default policy would need to preserve
the machine and post stored in existing projects. The choice is made on
creation, and the project format needs no new preference field.
