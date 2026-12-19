## #7376 - The T pocket's star cell is not refused; the fallback comes from the hop law

**Decided.**

- Which of the three steps it was: **none of them**. On control 2's
  geometry (T pocket in a 100 x 100 square, bar X-50..50 Y20..50, stem
  X-15..15 Y-50..20, tool-centre area = the pocket inset 4 for the D8,
  helix D6) `star_cell` returns `Some`: the star exists where the issue
  proves one does.
- Step 1, `wide_enough(center, 0.5 * 2.8 * r = 5.6)` = **`Ok(true)`**. The
  decision value is the arm ends: the 90 degree corners of the bar's ends
  and of the stem's floor sit `5.6 * (sqrt 2 - 1) = 2.32` mm outside the
  opening, under the 5.6 mm half-width; the erosion by 5.6 stays one piece
  (the channels are 22 mm wide in the tool-centre area, 10.8 mm eroded).
- Step 2, `Star::new` = **`Some`, five rows** (`rho` 2.0, 3.2, 5.12, 8.19,
  13.11; 170 vertices a row). The decision value is the entry's disc: from
  the seed the entry picks, `(0.000, 31.010)`, the 3.001 mm orbit disc
  stands **+7.010 mm** inside the first row's kernel - the kernel's walls
  there are the stem's `x = +-11` and the bar's `y = 24`. The sixth row
  (`rho` 20.97) is where the opening stops being one loop; a later row can
  only stop the ladder, it cannot empty it.
- Step 3, the closing filter `(c.min_rho() - rho_c).abs() < 1e-9`, **cannot
  refuse at all**: `radii[0]` is `rho_c * 1.6f64.powi(0)`, which is `rho_c`
  bit for bit, so any star that has a row has `min_rho() == rho_c`. An
  empty row list already made `Star::new` return `None`. The filter is dead
  code on the `Some` path, and it is not the cause.
- The four poles the issue names all pass row 0 as well (least signed
  distance from the pole to a row-0 kernel wall): `(0, 28)` +4.000,
  `(3.236, 30.974)` +6.974, `(6.236, 30.974)` +4.764, the preferred seed
  `(0.000, 31.010)` +7.010.
- So the reading in the issue - "`star_cell` returns `None`, then the plan
  goes to the growth rings" - does not reproduce. The refusal the run
  shows (`would reach 9 passes a level by retract hops (over 8)`) is the
  retract-hop law read on the plan's passes (`pocket_hsm::over_budget`,
  `HOP_BUDGET` 8), the same reading `5568-adaptive-benchmark.md` records for
  the open slot. That is the planner's pass structure, not the star
  admission.

**Why.**

- The pin is `adaptive::tests::the_control_2_t_pocket_is_a_star_cell`: it
  builds the issue's own pocket, hands it the centre area the plane planner
  builds, takes the seed from `preferred_seed` as `pocket_hsm::choose_entry`
  does, and asserts the deciding value of each of the three steps - the
  width law's verdict, the star itself with the corner radius as its first
  row, and the star's rays (13 mm to 77 mm about the seed, so it is the
  whole T and not a sliver). A refusal now names the step by its own
  message instead of being inferred from the fallback note.
- The numbers come from a faithful port of `radial`, `disc_in_kernel`,
  `wide_enough`, `preferred_seed` and the row ladder to Python with shapely
  round-join offsets, run at 64 and 4096 segments a circle (Clipper's 5 um
  arcs are the coarse end). Every margin above is a millimetre or more, so
  the verdict is nowhere near a threshold. **cargo was not run for this
  branch** (the dispatch forbids it): the pin is analysed, not observed
  green.

**Dropped.**

- The fix. Nothing in `adaptive/star.rs` changed - no threshold, not
  `wide_enough`, not `NOISE`, not the row ladder, not the filter; the seed
  search is untouched as well. `HOP_BUDGET` (8), `NONCUT_PER_CUT`,
  `MOVE_BUDGET` and `HSM_REST_MAX` are untouched. No morphing spiral was
  built.
- Why: the maintainer's decision 4. The issue's own status (2026-12-16)
  and `docs/design/path-kernel-k0-rev3.md` (1.3) say #7376 "is not fixed in
  the old planner" and closes as "fixed by the core"; `ROADMAP.md` puts
  control 2 in #4895 milestone a. A change that made the T pass by moving a
  horizon - a wider `wide_enough`, a smaller star rule, a raised hop budget
  - would hide a real fallback, which the dispatch forbids outright.
- Also dropped: asserting the whole toolpath. Control 2's spiral (one
  continuous spiral, radial step at most 1.5972, 0 CW steps, the outer
  loops on the outline) is milestone a's output; the old planner's morph
  over this star is not being claimed to meet it.

**Risk.**

- The branch carries a pin that passes by analysis, not a red reproduction.
  If it is red on a runner, its first failing message names the step and
  the value, and the conclusion changes to "the T *is* refused there" with
  the number in hand - the decision file then needs one edit, not a
  rewrite.
- Control 2 still fails: the plan still falls back to the Offset rings, and
  this branch does not claim otherwise. The fallback note stays, by design:
  it is the true reading of a plan that needs 9 retract hops a level.
- Cost to change later: low. Deleting the pin is one hunk; nothing in the
  generator depends on it.
