## #2846 - The program-gate sim judges wall cells on a finer local lattice

**Decided:** the program gate's column verdict is followed, on the plain
one-frame column grid, by `stock_sim::refine_walls`. Each column that is
not already a gouge and whose cell holds a part wall (the #299 slack
absolved it, or the part top steps by more than one cell to one of its
eight neighbours or ends there, also when the column's own centre is air
beside the part) is cut again on a sub-lattice of that one cell, with the
program moves whose tool can reach the cell, and judged by the same
`deviate` law, slack included. A convicted sub-column convicts the column
at the sub-lattice's worst depth. The sub-cell is `2 * tol`, at most 32
sub-cells along each cell edge, so a cut more than `3 * tol` past a wall
always holds a sub-column centre beyond the slack. A program that needs
more than 4 000 000 (cell, move) pairs or 2^29 sub-cell cuts is refused by
name (`WALL_REFINE_REFUSAL`), never passed.

**A refusal keeps the column verdict** (review of #7583). The refusal comes
before the refinement touches the verdict, so the gate keeps each gouge the
column verdict found: a gouge stays a gouge and blocks the post. The
refusal is said by name on the post's not-judged line ("stock sim did not
judge this program below one stock-sim cell: ..."). With a clean column
verdict, that line follows the not-judged law of `posting_sim`: it blocks
the post where an operation has no generator-time verdict (or the program
cuts nothing across setups, or a kept part moved); where each operation has
one, the post goes on with the line shown, as on `main` before this change.
The setup sheet, the readout and the MCP render show the column verdict.
Dropped: blocking each program past the budget. The budget is reached by a
normal finishing job (about 30 000 short moves along one wall); `main` posts
those programs on the column verdict, and their generator verdicts judge
each path, so a block would refuse correct work that no judge convicted.

The app runs the refinement only where it is honest
(`crates/app/src/stock_sim_refine.rs`):

- every part is a full-fidelity B-rep import (a face table and no
  reduced-fidelity record), so its facets stand within the importer's
  chord cap (0.005 mm, half the verdict tolerance) of the designed
  surface;
- no operation of the program declares a credit (a chamfer's break, an
  engraving's mark, a corner relief): those are read on the coarse
  columns after the verdict;
- the stock is the plain column grid of one frame (no carry, no block
  left behind).

Elsewhere the column verdict stands as it was.

**Why:** the issue named two options: a finer local lattice near the part
walls, or a judge on the swept tool's wall distance. The finer lattice
reuses the tool atoms and the `deviate` law that the gate already trusts,
so the refinement cannot disagree with the coarse verdict on what a gouge
is; it only reads more places. Its starting block is the stock top and it
replays only the given moves, so a left-out move (a drill's cycle, an
electrode) can only hide a cut, never invent one.

The guards come from the first attempt (branch `issue/2846-sim-wall-overcut`,
head 757794c20), which refined every program and failed 7 app suites with
false gouges. On a plain mesh (STL) a bore cut on the fitted circle stands
past the mesh chords by their sagitta, which is wider than `tol` on a
coarse mesh: a sub-cell reads that band as a gouge the whole wall deep
(`bore_core`), the same law #689 fixed for STEP by a finer tessellation. A
plain mesh carries no designed surface, so no sub-cell verdict can tell
its chord from an overcut. The credited cuts (chamfer, edge break,
engraving, corner relief) failed because their credits read coarse
columns.

Reading: at d 0.05 mm on `Milling-test.step` the gate counted 0 gouge
cells on `main` and now names a gouge (`bore_facet_sagitta`); d 0 stays
clean; d 0.1 stays a gouge.

**Dropped:**

- A judge on the swept tool's distance to the wall facets. It needs an
  exact distance from each tool atom (flat, ball, bull, cone) along each
  move to the mesh, a second geometry law beside `deviate` that could
  disagree with it, and it meets the same chord-sagitta limit on a plain
  mesh.
- A finer lattice for the whole grid: the cost grows with the square of
  the refinement everywhere, not only along walls.
- A slack widened by an estimated chord error on plain meshes: the error
  to a designed surface is not known for a mesh, and a guess would either
  hide overcuts or convict correct passes.
- Refining credited programs by passing the credits into each patch: the
  credits are written for coarse columns; doing so is a separate change.

**What stays open:** a sub-cell overcut on a plain-mesh part, on a program
with a declared credit, or on a carried body is still read only on the
coarse lattice. The toolpath check (`cuts past the finish surface`) still
holds those posts, as it held d 0.05 before this change. So is a program
past the refinement budget (said on the not-judged line). A fin or rib
narrower than one cell that holds no column centre is seen by neither
lattice: wall cells are chosen from the part heights at column centres
(review probe: a 0.5 mm fin on a 0.625 mm lattice, cut away, 0 gouge cells
on `main` and here).

**Cost to change:** the refinement is one module
(`crates/sim/src/stock_sim/wall_refine.rs`), the law of when it runs is one
module (`crates/app/src/stock_sim_refine.rs`), and one call in
`crates/app/src/stock_sim.rs`. A guard can be lifted alone (for example the
credit guard, once the credits read refined columns); the pins in
`crates/sim/tests/gouge_laws/wall_refine.rs` and
`crates/app/tests/bore_facet_sagitta.rs` stay.
