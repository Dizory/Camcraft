## #7236 - the plunge law reads the sure cuts of its own setup over a carried stock

**What was decided.** A setup whose stock is carried from an earlier setup
has no sure grid (`PriorPlan::simulate_sure` refuses it), so law (d3)'s
`plunge_too_deep` was never re-read against the program ahead there. Now,
when no sure grid exists, the advisory plunge law alone reads a second
grid, `PriorPlan::simulate_setup_sure`: the stock that entered the
consumer's setup read as a box: every column of the carried lattice
starts at the top of a box that holds the whole uncut stock, read from the
stock's own shape (`stock_sim::stock_bounds`) and carried through the
setup turns (`carried_top`), WITHOUT the earlier setups' cuts; then it is
lowered only by the sure cut (`stock_sim::simulate_sure`) of the operations
ahead in the consumer's own setup. A plunge that this grid shows within one
stepdown of the surface is acquitted; every other plunge stays named.

**Why.** The grid bounds the material from above at every cell: it starts
from more stock than there is (the earlier setups' cuts and the stock's
own shape are left out, so a rib between two cell centres is inside the
box), and the sure law lowers a column only where one move's disc covered the whole
cell. So it can keep a false finding, never drop a true one. The issue's
case - a rest rough plunging through a pocket that the rough of the same
setup cleared - is acquitted; a plunge into stock that the rough left is
still named (pins in `crates/app/tests/plunge_rest_rough.rs`).

**Dropped.**
- Giving the carried setup a full sure grid (crediting the earlier setups'
  cuts too). Their cuts are read on the carried lattice at the cell centre,
  so they are no proof of air (#6260); a sure carry is a larger change.
- Using the new grid for the rapid law (`rapid_in_stock`), the undercut and
  the mark laws as well. Those findings hold the post; the change keeps
  them on the existing sure grid only, so no blocking verdict moves here.
- Reading the centre-sampled prior grid for the plunge law: a ridge
  narrower than a cell reads as cut there.
- Review pins (#7435 M2, M3): the earlier-setup pin uses three plain
  "Same as" setups (the clearing rough in Setup2, a carried segment), not a
  flipped carry, because the two-setup form puts the earlier cuts in the
  first segment only and no helper for a flip exists here. (The 3 x 3
  bound of that rework is replaced, see the next entry.)
- Rework of review 6388956298 (BLOCKER): the first rework raised each
  carried column to the highest of its 3 x 3 block. That is no bound: the
  carried columns are themselves sampled at the cell centres, so a 0.1 mm
  rib of a stock from model between two centres was in no column and a
  true plunge warning was removed. The box start replaces it (pin
  `a_plunge_across_a_rib_between_the_grid_centres_is_still_named`, red
  with the old start). Dropped: a tighter bound from the stock mesh per
  column (a column's true top over its whole cell) - more code for fewer
  false findings; the box is enough for the issue's case.
- No bound (a stock that cannot be read, a non-finite corner) or no cut
  ahead in the consumer's own setup: no grid, the warning stays, and
  nothing is replayed (review SHOULD-FIX, cost). The carry and the replay
  check for cancellation. Dropped: one shared grid for all the operations
  of a setup; each operation still has its own cache, as the sure grid has.
- Review SHOULD-FIX also on main (the shared plunge check reads only the
  cells whose centre is inside the cutter disc): not in this PR's scope;
  it touches the same-setup sure grid of every plunge and needs its own
  issue and review.

**Cost to change later.** A plunge through air that only an EARLIER setup
cleared is still named in a carried setup (for example a rough in Setup2
that plunges through a level cut in Setup1). A sure carry of the earlier
setups' cuts would remove that; it would replace `simulate_setup_sure`'s
uncut start and could then also serve the blocking laws after its own
review.
