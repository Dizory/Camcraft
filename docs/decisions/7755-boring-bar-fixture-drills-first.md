## #7755 - The boring bar fixture drills its hole first

**What was decided.** The boring bar fixture of `through_drill_counterbore`
now makes a drilling operation before the Bore cycle: `boring_bar()` in
`crates/app/tests/through_drill_counterbore/geometry_credit.rs` pilots the
hole through with a Ø5.00 drill (the catalog DR-0550 at diameter and shank
5.0), then runs the Ø5.50 bar. The pilot is smaller than the bar: the
fixture centre follows the pilot radius,
`chord_band_centre(2.5 * 0.125, SIDES)`, because the smallest tool sets
the lattice cell. The #7547 law (`bar()` in `crates/app/src/operation/bore_ahead.rs`)
stays as it is, and the merge of #7554 stays.

**Why.** The stock of this fixture is a solid box
(`world_with_import` in `crates/app/tests/through_drill_counterbore.rs`);
the modelled hole exists only in the part mesh. A boring bar cuts at its
wall and opens nothing on the hole's axis, so the bar law refuses a bar
with no hole ahead of it. The fixture's program was incomplete; the law
is correct for this stock. The refusal text itself gives this remedy:
"add a drilling operation, as deep as the bar's lowest point, before the
boring bar". The pilot must stay below the bar's size: the first version
of this fix piloted at the modelled true size (Ø5.50), and the review of
PR #7763 (tank-mk's probes, worker-3's change request) showed the drill
then makes the whole wall, the bar cuts air, and both tests stay green
with the bar removed. A Ø5.00 pilot leaves the chord band to the bar: the
report credits it to the bar again (3 cells at the wall, 0 gouge cells).

**What was considered and dropped.** Reverting #7554: dropped, because it
would remove a safety law with its own approved decision file
(`docs/decisions/7547-bar-needs-a-hole-ahead.md`). Teaching the law to
read the modelled hole: dropped, because the law reads stock facets by
design, and the model is not a machining program. The Ø5.50 true-size
pilot: dropped on the review evidence above.

**What it costs to change later.** The shared `cycle_case` is unchanged,
so the reamer, circular mill and STL drill siblings are unchanged and
still pass. A later fixture that wants a bar with no hole ahead must set
its own stock, because the law refuses that program by design.

**Record.** Head c2a7489fe (the Ø5.50 pilot) passed the module 36/0/1 but
made the two tests vacuous; head with the Ø5.00 pilot is recorded in the
PR comments. The chord credit note of the bar: "3 cell(s) at the wall of
the through hole Ø5.50 mm ... not judged", 0 gouge cells.

**Reshape for the quick plan** (#7765; order of the main session,
2026-12-19). The quick gate plan exits 2 when a rooted test file changes
outside its `#[test]` fns (#7765): a hunk outside the fns takes the plan
to a module filter that the tool refuses. The fixture now lives inline in
the two test fns (`one_setup_boring_bar`, `side_on_boring_bar`), so every
changed line sits inside a test fn and the plan maps it to the test. The
base `boring_bar()` helper stays in the file unchanged: deleting it is a
hunk outside the fns, and an unused helper fails the clippy step
(`--all-targets -D warnings`). One documented reference inside
`one_setup_boring_bar` keeps the helper in use; the helper and the
reference are deleted together when #7765 lands. The assertions and the
Ø5.00 pilot stay the same, and no xtask change is made.