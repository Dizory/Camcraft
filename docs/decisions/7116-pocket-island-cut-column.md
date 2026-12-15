## #7116 - A pass start in material: down a cut column before a plunge into material

**What was decided.** When the planar ladder must enter a pass start in
material (`descent_dive::entry_restart`), the asked helix crosses prior
cuts, and no air lead or ramp fits, the ladder now tries one more stand-in
before the plunge into material. It feeds down a column that this level
already cut, then feeds in at depth to the pass start
(`machining2d/cut_column.rs`). The column is a point on a cut of this
level at depth where the whole tool disc is already cut
(`plunge_law::disc_cleared`). Its chord to the pass start must stay in
the level's certified area, miss the planned passes, and, with the
descent, cross no prior cut. The note names it: "... - down the cut
column at (x, y) and in at depth instead". It is a named stand-in entry
(`EntryStandIn` on a start-side ladder), not a dive.

Where a plunge into material still stays, the `Descent::Named` push now
marks it for the `stand_in_dive` warning on a ladder that is not
start-side (`entry_warn::mark_stand_in`), as Slot's dive is marked. Also,
`is_stand_in_dive` now counts the "plunged into material at the plunge
feed" tail. The fix is in the shared level walker, so pocket, slot,
circular, bore, chamfer and trace get it.

**Why.** The crossing law of the helix (`arc_cross`) mirrors the
verifier's `Crossing` warning, and that warning blocks the post. So a
helix that crosses a prior cut stays refused. The issue's second
expected option (go down where the level is already cut, then move in at
depth) removes the plunge into material and does not weaken a check.

**Considered and dropped.**
- Excuse a crossing in cut air in the helix check: this would post paths
  that the verifier flags as a blocking `Crossing`, or it would need a
  looser verifier law. Both weaken a safety check.
- Put the cut-column entry before the air lead or the ramp: those entries
  are closer to the asked entry. The cut column is the last stand-in
  before the plunge, so other paths do not change.

**Cost to change later.** Low: one function in `cut_column.rs`, one
call in `entry_restart`, one tail in `STAND_IN_TAILS`.
