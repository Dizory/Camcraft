## #4895 - Step a6: the leave bounds and the finish stage (stage 7)

**Decided.**

- Step a6 is row a6 of section 7.2 of `docs/design/path-kernel-k0-rev3.md`:
  "finish (7): new stage (4.5)", law `finish_lap`. The stage function is
  `finish::finish(lap, swept, cuts, places, input)`:
  - `lap`: the cutter-centre area at leave 0 (the pocket less the tool
    radius). Its loops are the laps.
  - `swept`: "the region cleared by the clearing plan" of 4.5, as the area
    that the clearing tool centre swept (for the spiral: the disc of its
    closing lap).
  - `cuts`: the clearing cuts as tool-centre polylines at depth, in cut
    order (the input of `load_limit`, a5).
  - `places`: the convex corner places of the clearing
    (`CornerPlace`, a3; `4895-convex-corner-place.md`).
  - `input`: the leave, the plan tolerance, the lead in (kind, radius,
    sweep), the lead out (radius, sweep, lift) and the overlap.

  It returns `Verdict<Finish>` (the laps in cut order and the readings) or
  a `FinishRefusal` (the named refusal with its place, and for a reading the
  reading and its bound). No other stage changes, and no recipe calls it
  yet (a8, a9 do). The kernel stays behind `CAMCRAFT_PLANNER`; no default
  changes.
- The laps follow the loops of the cutter-centre area, which have their
  interior on the left: the outer wall counter-clockwise and an island
  clockwise (climb with M3, 4.5). Conventional milling is not in milestone
  a; the stage has no direction input.
- The order of the laps: the outer laps first, then the islands, in the
  order of the region. Control 4 lists "outer wall R46 CCW; pin R19 CW" in
  that order; 4.5 names "the order of the laps" as an output but gives no
  rule.
- The start of a lap: the middle of the edge nearest to where the tool
  comes from (the end of the clearing, then the end of the lap before)
  where both leads fit. The middle of an edge has one direction, so the
  lead into it is tangent. With no fit on any edge the lap is
  `FINISH_NO_LEAD`.
- The leads (`4895-finish-leads.md`): a tangent arc, or an S-lead (two
  tangent arcs of the same radius and sweep, of opposite turn). The arc that
  meets the lap turns left (G3), to the cleared side. The lead out is a
  tangent arc that turns left (G3) and rises from the floor by the lift in
  proportion to its angle, so that it ends at the lift (4.5 "the lift of the
  lead-out"; 6.1 "G3 R5, lift 0.5"). The points of an arc lie on the exact
  circle, at most 0.5 deg apart: two neighbour moves break by 0.5 deg, and
  the joint with the lap by 0.25 deg (below the 1 deg of the law).
- A lead fits when it stays in the cutter-centre area (grown by the
  tolerance) and meets no more than the lap may meet: the same bound as the
  lap, read the same way. A point in the swept region meets 0.
- `FinishLap::plunge` is the start of the lead in when that start is in
  the swept region: "a plunge point in cleared material for each lap that
  cannot be reached at depth" (4.5). Otherwise it is none, and the lap is
  reached at depth from the clearing; the link stage decides.
- The leave bounds (`4895-leave-bound.md`, Q13):
  - The rest is "for each tool-centre point of the lap, the distance to the
    region that the clearing tool centre swept": 0 in `swept`, else the
    distance to the cuts. That is the distance to `swept` when the edge of
    `swept` lies on the cuts, which the stage checks first
    (`FINISH_SWEPT_NOT_CUT`, within the tolerance). It does not trust the
    region that it is given.
  - The upper bound is read on each whole loop, the leads too, by bisection.
    The distance to a set is 1-Lipschitz, so the rest on a piece `a`-`b` is
    at most `(rest(a) + rest(b) + |ab|) / 2`. A piece is shown within its
    bound, or split. When it is shorter than the tolerance / 8 and still
    not shown within the bound, it is refused: a rest that cannot be shown
    within the bound blocks. A piece takes the corner bound only when both
    ends are in the same place and one end lies deeper in it than the piece
    is long.
  - The bound: the leave plus `FINISH_FIT_TOL` (0.005, the fit tolerance of
    4.6) outside the places. Inside a place it is the corner rest bound
    `(leave + rho_c) / sin(theta / 2) - rho_c` plus 0.005. rho_c and theta
    come from the place: its round is tangent to both walls of its vertex.
  - The lower bound is exact: the least distance between each clearing
    segment and each lap edge, at least the leave less `LEAVE_LOW_TOL`
    (0.0005). A cut that starts outside the lap crossed the leave and reads
    0. Both bounds refuse as `FINISH_UNCLEARED`, as the decision names it
    ("breaks either bound"). The refusal names the reading and the bound.
- Each place must stand at a sharp corner of the lap: a lap vertex within
  the tolerance of `leave / sin(theta / 2)` from its vertex, away from the
  round. Otherwise the place is `FINISH_PLACE_NOT_A_CORNER`: a place of
  another region would widen the bound where the lap has no corner.
- Refusals, each a named `const`: `FINISH_NO_LEAD` and `FINISH_UNCLEARED`
  (4.5); `BAD_FINISH_INPUT` (stage Recipe: a value that is not finite,
  below 0, a radius or tolerance not above 0, a sweep not in (0, 180 deg],
  or above 1e12); `BAD_FINISH_CUT` (a cut or swept point that is not finite
  or above 1e12 in size); `FINISH_NOT_PLANAR`;
  `FINISH_PLACE_NOT_A_CORNER`; `FINISH_SWEPT_NOT_CUT`;
  `FINISH_OVERLAP_LONG` (an overlap as long as its loop or longer: no
  silent clamp); `FINISH_GEOMETRY` (an offset or a clip of the geometry
  failed, for example a lead past the coordinate range); `FINISH_TOO_LONG`
  (above 4 000 000 cut points or reads, the work bound of a5).
- The distances are read through a grid of cells (`finish/grid.rs`). Its
  ring search is exact, and it is bounded in cells and entries
  (`FINISH_TOO_LONG` above the bound).

**Not pinned (no number in the design or the decisions).** The stage takes
these as inputs with no default, and the law holds for each probe of the
test (sweeps 15, 45 and 90 deg; overlaps 0 and 1 mm). The a8 and a9
recipes must give them:

- the sweep of the lead out (the measured 17.35 deg of the maintainer's
  control 1 program is not in a design or decision file);
- the sweep of the lead in, the radius of the lead in of controls 1 and 2,
  and the shape of the S-lead (Q14 pins only the tangent);
- the overlap of the lap.

The law test uses R5 for the leads (the only lead radius of the design),
and the lift 0.5 for controls 1 and 2. Control 4 gives no lift, so its test
uses 0.

**Why.**

- Decision 11 and Q13: the clearing leaves exactly the leave. The finish
  shows both bounds before it cuts, and refuses by name when it cannot.
- Prime Directive: the reads are exact (the distances, the lower bound) or
  read high (the bisection bound). A rest that the stage cannot show within
  the bound is refused, never passed.
- A required input with no default does not invent a number that the
  design does not give.

**Dropped.**

- The rest as a material reading (the deepest uncut point in the tool
  disc): it needs a sampled area for each read, and the design names the
  distance to the swept region.
- The lap rest read only at the lap vertices: a long straight edge has no
  vertex where the rest can peak (the law has a case).
- A default sweep or overlap: no number in the design.
- One refusal for each bound: the decision names `FINISH_UNCLEARED` for
  both bounds; the reading and the bound in the refusal tell them apart.

**Not covered.**

- 2D Contour (a9) uses this stage alone, with no clearing. With no cuts
  the stage refuses (`FINISH_UNCLEARED`, no reading). a9 must give the
  region that its own passes or the air clear.
- The floor checks after clearing and after the finish (design 6, "no
  uncut floor") read the whole floor. They are checks of the controls in
  a8, not of this stage.
- The arc flattening of the geometry (`geo2d::ARC_TOL`, 0.005 mm) is ten
  times `LEAVE_LOW_TOL`. A clearing region with a concave round (the
  inside corners of a T pocket) has chords up to 0.005 nearer to the wall
  than the exact round. The reading of control 2 is in the PR body.

**Cost to change later.** Medium. One module (`finish.rs`, `finish/`) and
its law (`tests/laws/finish_lap.rs`, `finish_refusals.rs`); no caller yet.
A change of the bounds moves the readings of each kind at step 3 or later.
