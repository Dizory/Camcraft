## #7859 - a FromPrevious setup reads the carried origin box, not its own unused block

**Decided (unattended, #7859):**
`setup_stock::effective_stock_aabb` returns the
carried origin stock box whenever `carried_origin_stock` resolves, and
the setup's own saved block only when no carry resolves. Previously the
own block was read first, so a `FromPrevious` setup that still held an
unused saved block (the audit fixture's Setup2, block Z -1..18 over the
carried Z -2..18) reported a bottom 1 mm off what the sim uses, and a
`BottomOfStock` height on that setup was 1 mm off. The pin is
`from_previous_setup_with_unused_saved_stock_reads_the_carried_origin_box`
in `crates/app/tests/setup_stock_source.rs`, beside the #7267 audit
test for the next hop (Setup3).

**Why:** The review of #7267 (mkinney,
https://github.com/NeoTech/Camcraft/pull/7267#discussion_r4969043953)
named the class one hop earlier than the audit BLOCKER it fixed: the
sim ignores a `FromPrevious` setup's own block, so the carried origin
box is the only box the heights and reports can stand on. The review
gave the fix shape: carry first when the setup resolves to
`FromPrevious` and the carry is `Some`; own block only when the carry
gives `None`.

**Dropped:** The review's literal form checks
`setup::effective(world, setup) == Some(FromPrevious)` before calling
`carried_origin_stock`. That check is dropped as redundant:
`carried_origin_stock` returns `None` unless the target setup uses
`FromPrevious` and the whole carry chain resolves (its own guard at the
top of the function), so "carry resolved" and "FromPrevious with a
resolved carry" are the same condition. The dropped form would repeat
the guard in two places. No behaviour differs between the two forms.
An `Own` setup never resolves a carry, so it reads its own block as
before; a refused carry falls back to the own block as before (the
existing OpSkew fail-closed pin still passes: no own block there).

**Cost of changing it later:** The order of the two boxes is
the whole decision. Reverting it re-opens the 1 mm height error for
every `FromPrevious` setup that keeps a saved block; the new pin goes
red with the revert, so the cost of a wrong reversal is one red test.