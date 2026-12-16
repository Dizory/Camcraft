## #6594 - a ride on exact edges passes the reduced-fidelity gate (S3a part 2)

**Decided.** A 2D Chamfer or a plain Trace on a model of reduced fidelity posts only when `operation::exact_ride::judge` proves each feed of the cached path on the exact line and circle edges of the model. Each other case keeps today's refusal, word for word.
- The loop: `operation::exact_loop` takes the points of the picked chains from the exact edges (chords within 0.00025 mm, arc fit 0.0005 mm). It is all or nothing for the operation. A model at full fidelity keeps its mesh loop, its moves and its stamp.
- The rule: it reads the moves, not the loop. A feed is a vertical plunge or lift over the edge, or a level move that stands on the edges at every point. `geometry::level_edge::prove` gives a bound over the whole move, not samples. No lead, link or ramp is excused.
- The budget is 0.010 mm for all shares together: the measured gap, the level error, the rounding of the posted words (3 half digits for a line, 6 for an arc, in mm or inch) and the ride error.
- The gate asks the rule live. No verdict is stored. The second clause of the gate (the excess floor) still applies.
- The program header gets one line for each operation that passes in this way.

**The stricter option is taken where the plan did not decide:**
- A face table is trusted only when `ImportModel` or `UpdateModel` read it in this session. A table from a project file, a copy or an undo serves the readouts and opens nothing. The user imports the STEP file again after a load. Thus a wrong table in a project file cannot open the post.
- An edge without a measured gap opens nothing, also when its stated tolerance is small.
- A cone that starts past its tip (`minimum_cone_radius` over 0) stays refused: that ride is an offset of the edge, and the rule does not know the air side.
- Open runs stay refused: their air entry is a feed away from the edge.
- Start and exit points, area controls, smoothing, pattern folders, a second setup, a turned, flipped or tilted work offset and a part in a spindle stay refused.
- A post script of the user's own, R-word arcs and a post that cuts arcs in chords are refused at the post by name: the rounding share does not cover them.

**Why.** The old refusal was correct: the ride was the edge of the mesh, and the mesh is off the true edge by its chord error. The exact edge with its measured gap is the first number that such a ride can be held to.

**Finding.** On the interface plate, the measured gap of every exact edge is from 0.0089 to 0.00999 mm. With the rounding share, no closed chain of the plate opens. The kernel gives an upper bound of the gap. A tighter bound opens more, and no change of the rule is necessary.

**Dropped.**
- A saved verdict, or a saved trust mark for the table: a project file could then open the post.
- A budget that does not count the rounding: the plate would open a few circles with less than 0.0002 mm left.
- A new text for the refusal that says why the exact ride failed (`judge` returns the reason): the wording is pinned by #6554, and the readout is slice S4.

**Cost to change.** Low. Remove the second condition in `op_problem` to get the old gate back.
