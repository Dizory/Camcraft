## #6545 - Name the operations that reach a program gouge across setups

**Decided.** Keep the program verdict and report its cell count, depth,
position, and tolerance as before. For a program that spans setups, keep
the selected cell's frame and cut height for attribution. Use the same
setup transform that carries stock. Run each operation on one column in
its own frame with the existing cutter simulation. Show up to five
operation labels with their setups, in program order. Say when no match
can be identified. The live Issues row opens the operation only for a
single match and uses the existing Checks action otherwise.

**Why.** Cached moves belong to their operation's setup, regardless of
which setup is open. A reported cell can be on the carried underside or
on a stock block that the program set aside. The displayed overcut
position predates this change. The naming code uses the cell's physical
cut height and only the operations on its stock block. The test
`a_flip_names_the_gouge_on_the_carried_underside` covers the underside.

**Dropped.** Matching in the active setup's frame can point to the wrong
operation. The one-setup naming approximation can combine a move's
deepest point with a different point on the move and can overstate a
shaped cutter's reach. The one-column test reuses the simulator's tool
profiles and move handling for multi-setup attribution.

**Cost to change.** The attribution data is transient. A later change
can revise the name format or navigation without migrating saved
projects. Changing the verdict for a side-on carry requires its own
proof that the through-bore chord credit preserves real gouges.

The three quarter-turn pins compare each refusal against the exact
baseline text before its new suffix. The clean program posts. The
side-on pin records the existing false refusal after a true-size drill
through a tessellated bore. Its pre-turn snapshot lacks the chord credit
applied to the final lattice. This slice keeps that refusal.

The names and navigation target are derived when the verification result
is read. Undo and redo invalidate the Issues cache. Opening a document
rebuilds the result from the saved operations, and a legacy operation
without a setup still resolves through the first-setup rule. Suppressing
the implicated operation can remove the row, and undo restores it.
