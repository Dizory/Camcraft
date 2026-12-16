## #7211 - the power gate reads the depth a pass bites in the stock ahead

**Decided.** When the spindle-power estimate of an operation is over the
machine's limit, the machine check reads it again at the axial depth that
the pass bites in the stock the operations ahead leave
(`crate::cutting_bite`). The width stays the full tool diameter (the
existing ceiling for the pocket and slot ladders). The depth is:

- the deepest column that the op's own moves lower in the grid that
  `rest::prior_plan` builds (the grid rest machining and verify read);
- plus a wall-skin allowance: the thickest stock to leave of the cutting
  ops ahead over this op's own, plus one grid cell, standing the op's
  nominal depth, charged as its area over the tool diameter;
- never more than the nominal `min(stepdown, flute length)`.

A read that fails (nothing cut ahead, a grid that cannot be built, a path
the column grid refuses) keeps the nominal estimate. The read runs only
for an op whose nominal estimate is over the limit, so a program within
its motor pays nothing.

**Why.** The issue's floor pass removes a 0.127 mm skin but was charged a
5 mm x D slot (60 times too much) and held the post. The stock ahead is
the only input that knows the skin. Keeping ae = D keeps the estimate a
ceiling: at one depth no narrower bite takes more power (power grows with
ae even after the thinner chip's higher kc).

**Dropped.**

- `stepover` as the width of a non-adaptive pocket (the issue's minimum
  "Done means"): the first zigzag row and each inner ring of a rough cut a
  full slot, so this would under-report a real rough. The module's own
  worst-case law says no.
- The sure grid (`simulate_sure`) as the prior: it keeps every cell that
  no one move covers whole, so each pass along a wall reads the full wall
  height and the skin pass is held again.
- A full per-move engagement (swept area of material at each instant):
  a new algorithm, larger than this issue; the depth read fixes the
  reported case with the existing sim.
- 2D Contour: at v0.32.0 `engagement` has no Contour arm, so a contour
  gets no power estimate at all and cannot be held by it. Nothing to fix
  here; a contour estimate is a separate feature.

**Cost to change.** One module (`cutting_bite.rs`) and one condition in
`machine::check_ops`. A finer engagement law later replaces
`bitten_depth` without a change to the gate's message or callers.
