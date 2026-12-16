## #6302 - tool library stack, convert preview, holder facts and indexable mill on the kit (slice G4)

**What was decided.** The convert preview and the component stack group use
the kit table (`table_custom`), with the kit tick, kit buttons and the kit
menu for "Add component". The holder facts use `prop_row`. The pickers, the
name, the seat count, the checkbox and the buttons of the "New indexable
mill" modal use the form seam and the kit. Rows, order, values, commands and
accessible names stay. The stack's number fields stay named by their head
and component, through the head label ids.

**Why.** Owner rule "conform to SolidCraft in all cases"; the tool list
already uses the kit table.

**Dropped.** The modal frame of the indexable mill stays on `window_chrome`
(its own slice). `tool_cutting_rows.rs` stays a raw grid: it is shared with
the Properties pane. The kit tick has no caption: its AccessKit name is set
by the caller (a gap for #6159: a kit checkbox with a name but no drawn text).

**Cost to change.** Low: each surface is one function.
