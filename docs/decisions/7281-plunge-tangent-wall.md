## #7281 - the plunge acquittal reads the columns wholly under the disc

**Decided.** `acquit_plunge_by_prior` (law (d3), the feed plunge depth)
reads the prior rest grid through a new private helper,
`prior_plunge_surface`. The helper reads the highest column whose centre
lies within the tool radius less the cell half-diagonal, plus the column
under the tool centre. Before, the acquittal read each column whose centre
lies within the full radius (`prior_surface`). The other users of
`prior_surface` (the rapid dive acquittal, the drill and reach laws) do not
change.

**Where the defect was.** The issue names `plunge_depth.rs` and its
footprint. A diagnosis run of the #7212 job (PR #7282 head `38e4c978`,
temporary prints only, not committed) showed a different place:

- The Floor operation's own rest has no cut under the descents, so law
  (d3) reads the stock top (Z 20) and convicts each fed entry. That is
  correct for the operation alone.
- The acquittal by the program ahead then reads the Rough operation's grid
  (cell 0.75 mm). Each surviving descent had one column under its disc at
  Z 20: the column whose edge meets the island face (centre 0.375 mm
  outside the face, 5.62 to 5.75 mm from the tool centre, radius 6). The
  columns wholly inside the disc stand at Z 10.127.
- So the acquittal read the wall height through a column that straddles
  the disc rim, and the conviction stood: 3, 3 and 2 findings for the
  link modes `clearance`, `retract` and `keep_down`.

**Why this reading.** The grid holds one height for each cell. It cannot
say where in a cell the material stands. A column that straddles the rim
can hold material that is wholly outside the disc - a wall face that a
tangent descent does not cut is the usual case. A column whose centre is
within `r - cell/sqrt(2)` lies wholly inside the disc, so its material is
material that the descent cuts. The pad is the same half-diagonal that
`prior_ball_surface` uses.

**What stays named.** Material that reaches more than one half-diagonal
inside the rim still stands in a column of the read. The pins:

- a descent tangent to a wall, over a floor that the program ahead
  cleared, is acquitted;
- the same wall with a descent that bites 0.5 mm into the face stays
  named (the straddling column is then within the read);
- the same tangent descent over a floor that no earlier operation cut
  stays named;
- the existing pin of a 12 mm disc over a 10 mm pocket (cell 0.25 mm)
  stays named.

**The cost.** A rim sliver of uncut stock narrower than about one
half-diagonal (0.53 mm on a 0.75 mm grid) no longer keeps a conviction of
this advisory law. The law never holds the post (#3525 pattern), and such
a sliver is a side cut of less than the grid's resolution, not a plunge
into stock. The collision and gouge laws do not use this helper.

**Dropped.**

- A threshold bump on the stepdown: it weakens the law for real material.
- A per-sample read of the prior grid at the 73 footprint samples: the
  verdict then depends on where a ring sample falls in a rim cell, not on
  the geometry.
- A change in `Rest::surface_before`: it is exact per point and is not the
  cause; the operation's own rest correctly has no cut there.
- A message that names the wall: the descent does not cut the wall, so no
  finding is the correct answer.

**To change later.** The helper is one function in
`crates/sim/src/verify/prior.rs`. A grid that records the part boundary
inside a cell could replace the pad with an exact read.
