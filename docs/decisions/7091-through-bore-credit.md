## #7091 - A recognised through bore is air on its true circle, not on its chords

**Decided.** The trial finding is a false gouge from the mesh, not a wrong
drill position and not a wrong setup frame. The numbers:

- The worst cell (3.33, 123.64) in the Top frame is 2.746 mm from the
  model's Ø5.5 hole at (6.0, 123.0). That is inside the true radius 2.75 by
  0.004 mm. The cell centre is 3.33 because the lattice starts at the stock
  corner X -2 with the cell 0.34375 (r 2.75 x 0.125, `auto_cell`).
- A 118 degree drill with its full diameter 1 mm through the bottom has its
  tip at Z -2.652. At 2.746 mm from the axis the cone is at
  -2.652 + 2.746 x cot 59 = -1.00. That is the reported Z.
- The import kept a chord error of 0.020 mm. Each facet of the hole wall is
  a chord that stands inside the true circle by up to its sagitta. So the
  mesh reads part (top 15) at that cell centre, and the verdict charged
  15 - (-1) = 16 mm. The lateral slack of `wall_slack` is the verdict
  tolerance (0.005 mm on that model: `DEV_TOL` 0.01 less
  `PROMISED_CHORD` 0.005, `verify::excess_floor_for`), which is smaller than the chord.
- The combined report (3.33, 55.36, z 16.00) is the same cell in the Back
  frame: Y 179 - 123.64, Z 15 - (-1).

What this PR changes: after the declared credits, the program verdict
recognises the model's vertical through holes on the verdict's own facets
(`drilling::analyze`, a circle fit to the wall vertices). A gouge column
whose centre is strictly inside such a bore's trusted circle is set to
unjudged (NaN), as a column of air is. The trusted radius is the fitted
radius less the worst distance of a wall vertex from that circle. A bore
whose wall vertices are more than 0.02 mm off the circle
(`BORE_FIT_LIMIT`), or are not found, credits nothing. A column whose part
top stands above the bore's entry keeps its verdict. Blind holes are not
credited. The credit runs only when the verdict has gouge cells.

**Why.** A credit against the true surface is not a looser tolerance. A cut
on or outside the true circle still convicts at its full depth
(`a_drill_off_a_coarse_hole_is_still_a_gouge`,
`a_flipped_setup_that_drills_at_the_unflipped_position_is_a_gouge`). The
#864 law ("false gouges on a concave wall are the safe side") is about the
tolerance. This credit does not change the tolerance. It uses the circle
that the wall's own vertices define, and the mesh promises that those
vertices are on the true surface. Without the credit, each true-size
drill in each round hole of a coarse import can block the post with a gouge
as deep as the part.

**Dropped.**
- Widening `wall_slack` by the model's chord error: it would loosen the
  verdict on every wall, also on convex walls, where the mesh already
  stands inside the true part (#864).
- Crediting from the drilling operation's own hole list: the operation
  would then excuse its own cut. The credit reads the model only.
- A frame change in the carried verdict: the reduction shows that each
  setup is judged in its own frame
  (`a_flipped_second_setup_drilling_the_coarse_hole_from_both_sides_is_no_gouge`).

**Cost to change.** One sim module (`stock_sim/true_bore.rs`), one app
module (`stock_sim_bores.rs`) and four lines in `stock_sim.rs`. Remove the
call in `simulate_program` to go back to the mesh-only verdict.
