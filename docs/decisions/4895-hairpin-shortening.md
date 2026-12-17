## #4895 - A hairpin turn-back shortens only along a fixed list

**Decided.**

- The default turn-back is a half circle of radius 2.5: the return runs on
  the front 5 behind the cut front.
- A stroke is too short when the default turn-back, the return and the
  biarc into the next front do not fit in the region with g <= rho.
- Then the stage tries the diameters 4.0, 3.2 and 2.4, in this order, and
  takes the first that fits.
- It never goes below 2.4. If none fits, the stroke is refused
  (`HAIRPIN_NO_ROOM`), and the fronts strategy reports `FRONTS_NO_ROOM` to
  the fallback chain.
- Each shortened turn-back gives one note: the stroke, the diameter and the
  place.
- The values are the values of control 4. Whether they scale with the step
  or the tool is open question Q5 of the design.

**Why.**

- Control 4 uses exactly this list, and 2 of its 80 strokes need it.
- A fixed list gives the same plan for the same input (law L1) and a short
  test.
- 2.4 is 1.5 times the step 1.6. The return then stays behind the last cut
  front by more than one step, so it cuts no new material.
- A refusal at the end of the list, and not a smaller turn, keeps the
  engagement in the turn under the load limit.

**Dropped.**

- A continuous search for the largest diameter that fits: the plan moves
  with small changes of the input, and the law test gets harder.
- A straight return (a zero radius turn): it reverses the tool in place and
  breaks the tangent rule.
- Skipping a short stroke: it leaves uncut floor.

**Cost to change later.** Low. The list is a recipe parameter.
