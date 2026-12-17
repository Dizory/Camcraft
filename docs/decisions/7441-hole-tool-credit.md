## #7441 - What a later operation may count on after an earlier tool

**Decided.** One function (`rest::credit::of`) says which column an earlier
operation surely removed: a radius, and how far above the tool's tip that
column ends. Every reader of the program ahead gets its numbers from it. The
match on the tool kind is exhaustive, so a new kind does not compile without
a decision.

| Kind | Credit |
|---|---|
| End mills, chamfer mill, twist drill, flat drill, spot drill, boring bar, lathe inserts, waterjet, laser | As before: the diameter, with the ball, corner, cone or nose at the bottom |
| Counterbore, no pilot | The diameter down to the cutting face (the tip) |
| Counterbore with a pilot | The diameter down to the cutting face. The pilot adds nothing |
| Reamer | The diameter above the lead chamfer |
| Tap, thread mills | The core of the thread (`thread_op::sim_radius`, as the stock simulation reads it) |
| T-slot, keyseat, dovetail, lollipop | Nothing |
| Center drill, form mill, probe, torch, electrode, wire | Nothing |

**Why.**

- A pilot does not cut. It runs in a bore that an earlier operation made
  (generation refuses it otherwise), and that bore has its own credit. A
  credit for the pilot could only exceed the bore.
- An undercut head cuts under a roof. The column grid removes everything above
  a tool, so any credit for the head removes a lip that stands. The neck's slot
  has the credit of the operation that cut it.
- Too little credit costs an air cut or a refusal. Too much credit is a rapid
  into solid.

**Old files.** The credited radius, the raised end and "credited nothing" are
in the rest digest, which is in the stamp of each operation that reads the
program ahead. Thus only an operation after a piloted counterbore, a reamer
with a lead, a tap, a thread mill or an undercut cutter becomes stale. No general salt changes.

**Dropped.**

- A second pass for the pilot, as the stock simulation sweeps it: see above.
- The flat face of a counterbore with no pilot in the pre-drilled entry. That
  reader keeps the 118 degree point for each tool that is not a flat drill. It
  credits less than the tool removed.

**Limit, not changed.** The R plane law reads the widest body of the tool over
the hole, one grid cell wider. Thus a drill of exactly the bore's diameter gets
the counterbore's face as its lowest R plane, and a plain re-drilled hole gets
the stock top. A narrower drill gets the low R plane.

**Cost to change later.** Low: one match arm for each kind.
