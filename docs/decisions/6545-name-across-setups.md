## #6545 - Keep the bore credit and name program gouges across setups

### Name the operations

**Decided.** The naming change kept the recorded cell count, depth,
position, and tolerance. For a program that spans setups, keep the
selected cell's frame and cut height for attribution. Use the same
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
projects.

The three quarter-turn pins compare each refusal against the exact
baseline text before its new suffix. The clean program posts.

The names and navigation target are derived when the verification result
is read. Undo and redo invalidate the Issues cache. Opening a document
rebuilds the result from the saved operations, and a legacy operation
without a setup still resolves through the first-setup rule. Suppressing
the implicated operation can remove the row, and undo restores it.

### Apply the through-bore credit in the frame that judges the cut

**Decided.** Run the same #7091 chord-band geometry check for the final
verdict and the snapshots before a side-on turn or a new stock block.
For a flip, apply it on each face before combining the verdicts. The
mirrored underside uses the earlier drill's mapped setup frame. Carry
the recorded credits into the report and post receipt.

Use the model's recognized through bore and the cut operations on the
stock block being judged that map to its current verdict face. Match
the physical drill radius and the centered cutting path to the bore.
Reuse the detected hole's B-rep cylinder axis and radius when available.
The mesh still defines the chord band.
Replay the cutter on the candidate column to confirm it explains the
observed cut height. A separate cutter that gouges that column keeps
the conviction. The incoming-stock comparison already receives the
credited final verdict.
It separates acknowledged, unchanged deficits on an unspanned column
lattice. Preparing incoming stock for the next operation returns the
physical body, with its cut columns intact.

**Why.** The pre-turn snapshot counted two chord-band cells that the
single-setup check credited for the same Ø5.50 mm through drill.
`a_side_on_snapshot_credits_a_true_size_drill_through_the_chord_band`
checks the post and the two-cell note. The new-block and carried-flip
pins check the same receipt. The independent stock-block pin checks
that a later mill leaves the earlier block's credit in its report.
The analytic-axis pin drills the stored B-rep center of a faceted bore
whose mesh-fit center differs from it.

Measure the worst reach of a departing snapshot on its own lattice and
part facets, with the same calculation as the single-setup verdict.
The offset drill, oversize drill, blind-floor drill, milled chord band,
adjacent gouge, and absent-bore pins compare the count, raw depth, and
printed reach in one setup and after a turn. The 26-sided bore pin
exercises a chord just beyond the existing sagitta limit.

**Dropped.** Applying the credit after combining faces or after moving
the stock loses which face and which operation cut the column. A
matched drill alone does not establish that it was the only cutter to
remove material there. The mill-first pin covers a mill that cuts the
band before the matching drill reaches a deeper height.

**Cost to change.** The credit and its receipts are recomputed from
the model, the current plan, and the stock at the point of judgment.
