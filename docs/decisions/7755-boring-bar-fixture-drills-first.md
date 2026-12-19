## #7755 - The boring bar fixture drills its hole first

**What was decided.** The boring bar fixture of `through_drill_counterbore`
now makes a drilling operation before the Bore cycle: `boring_bar()` in
`crates/app/tests/through_drill_counterbore/geometry_credit.rs` drills the
hole through at the modelled true size. The #7547 law (`bar()` in
`crates/app/src/operation/bore_ahead.rs`) stays as it is, and the merge of
#7554 stays.

**Why.** The stock of this fixture is a solid box
(`world_with_import` in `crates/app/tests/through_drill_counterbore.rs`);
the modelled hole exists only in the part mesh. A boring bar cuts at its
wall and opens nothing on the hole's axis, so the bar law refuses a bar
with no hole ahead of it. The fixture's program was incomplete; the law
is correct for this stock. The refusal text itself gives this remedy:
"add a drilling operation, as deep as the bar's lowest point, before the
boring bar".

**What was considered and dropped.** Reverting #7554: dropped, because it
would remove a safety law with its own approved decision file
(`docs/decisions/7547-bar-needs-a-hole-ahead.md`). Teaching the law to
read the modelled hole: dropped, because the law reads stock facets by
design, and the model is not a machining program.

**What it costs to change later.** The shared `cycle_case` is unchanged,
so the reamer, circular mill and STL drill siblings are unchanged and
still pass. A later fixture that wants a bar with no hole ahead must set
its own stock, because the law refuses that program by design.

**Record.** After the fix, `f0_through_drill_counterbore` gives 36
passed, 0 failed, 1 ignored (176.15 s) on branch `issue/7755-red-main`.
The chord credit note stays: "2 cell(s) at the wall of the through hole
Ø5.50 mm ... not judged".