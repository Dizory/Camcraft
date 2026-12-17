## #7236 - the plunge law reads the sure cuts of its own setup over a carried stock

**What was decided.** A setup whose stock is carried from an earlier setup
has no sure grid (`PriorPlan::simulate_sure` refuses it), so law (d3)'s
`plunge_too_deep` was never re-read against the program ahead there. Now,
when no sure grid exists, the advisory plunge law alone reads a second
grid, `PriorPlan::simulate_setup_sure`: the stock that entered the
consumer's setup, carried through the setup turns WITHOUT the earlier
setups' cuts, each column raised to the highest of its 3 x 3 block, then
lowered only by the sure cut (`stock_sim::simulate_sure`) of the operations
ahead in the consumer's own setup. A plunge that this grid shows within one
stepdown of the surface is acquitted; every other plunge stays named.

**Why.** The grid bounds the material from above at every cell: it starts
from more stock than there is (the earlier setups' cuts are left out), the
3 x 3 raise turns a centre-sampled top into a bound of its whole cell, and
the sure law lowers a column only where one move's disc covered the whole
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
  first segment only and no helper for a flip exists here; the whole-cell
  bound is pinned by a unit test of `simulate_setup_sure` on a one-column
  ridge, because a box stock enters a carried setup with even tops and no
  integration fixture made the bound change a verdict.

**Cost to change later.** A plunge through air that only an EARLIER setup
cleared is still named in a carried setup (for example a rough in Setup2
that plunges through a level cut in Setup1). A sure carry of the earlier
setups' cuts would remove that; it would replace `simulate_setup_sure`'s
uncut start and could then also serve the blocking laws after its own
review.
