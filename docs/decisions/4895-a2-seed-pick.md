## #4895 - Step a2: the seed of the entry stage and the check of a picked S

**Decided.**

- Step a2 is row a2 of section 7.2 of `docs/design/path-kernel-k0-rev3.md`:
  "entry (6): the seed and the pick check (3.3); the #3327 pick becomes
  allowed", law `seed_pick`. The shared stage is the entry stage (6). No
  other stage changes.
- The seed is a function of the entry stage, `entry::seed(region, choice)`.
  `EntryChoice` carries the pick (`with_pick`, `pick`); a pick with a
  coordinate that is not finite is refused (`BAD_PICK`).
- The check of a picked or a computed S, in this order:
  1. `SEED_KEEP_OUT`: the exact distance from S to the keep-out is below
     r0 + the tool radius (the helix with the tool on it comes nearer to the
     keep-out than the tool radius). A pick inside the keep-out is named
     here, not as `SEED_OUTSIDE`: the keep-out is the cause that the user
     can see.
  2. `SEED_OUTSIDE`: S is not inside the clearing region (the cutter-centre
     area of the level: the pocket less the tool radius and the leave, less
     the keep-out grown by the tool radius).
  3. `SEED_NO_ROOM`: the distance from S to the nearest wall of the
     clearing region is below r0. The refusal names the nearest wall point
     as its place.
  Each refusal is a `SeedRefusal`: the named `Refusal`, the smallest
  distance found, and how far the point must move at least; `text()` gives
  the status-line text with the numbers (a `Refusal` holds only a static
  fix text).
- r0 is the helix radius of the choice, or half the tool radius when none is
  typed (the default of the helix entry of a1; design 3.2 "the helix
  diameter / 2").
- A pick that fails is refused. It is never moved.
- With no pick, S is the centre of the largest inscribed circle of the
  clearing region (decision `4895-controls-pick-the-seed.md`), and the
  status line names it as the computed entry. The search: start points on
  the medial axis of the clearing region and on a 48 by 48 grid over its
  box, the 16 best refined by a compass search on the exact room (the
  smaller of the wall distance and the keep-out gap less the tool radius);
  the largest room wins, the lowest X then Y on a tie. The computed S then
  passes the same check. A clearing region with more than 20 000 edges is
  refused by name (`SEED_TOO_LARGE`, "pick the entry point"): the work of
  the search stays bounded.
- No caller in this step: the boundary field (a3) and the recipes (a8, a9)
  take S. The helix of a1 keeps its place (tangent to the first cut). All
  kinds stay old; the default does not change; posting of kernel paths
  stays held.
- The app side of #3327 (the start point of 2D Adaptive, still open) does
  not change in this step: the old planner stays the default. The kernel
  takes and checks the pick now; the app passes the pick to the kernel at
  the recipe PR of 2D Adaptive (a8).
- HELIX_SLOPE (the review of #7437, SHOULD-FIX). The refusal is reachable:
  the sampling keeps each chord within half the angle tolerance, so the
  shared check fires only where the rounding of the numbers moves a sample.
  On a level 1e13 deep the depths are spaced 0.00195 apart and a chord of
  D6 at 3 degrees drops about 9 spacings; a chord of 10 spacings is 3.3
  degrees. The law `a_sampled_helix_move_steeper_than_the_typed_angle_is_refused_by_name`
  pins it. It is not dead code: it is the guard against the rounding of
  far coordinates, and it stays.

**Why.**

- Section 7 gives a2 as the step after a1, with its law name.
- Design 3.3 names the three refusals and "the fix text says how far the
  point must move": a number that a static fix text cannot hold.
- The keep-out first: the clearing region already leaves out the keep-out
  grown by the tool radius, so a pick near a fixture would else be named
  `SEED_OUTSIDE` or `SEED_NO_ROOM`, with no word of the fixture. The exact
  distance also catches a helix that the polygon of the grown keep-out lets
  through by its chord error (the case of BLOCKER 1 of the review of #7437).
- The medial axis finds the centre of a narrow piece that a grid misses; the
  grid covers a round region, whose medial axis is one point. The check is
  exact either way, so a weaker search can only give a smaller room, never
  an unsafe S.

**Dropped.**

- One seed for each piece of the clearing region (design 2.4). The step
  gives one S for the whole region. A piece that S does not reach is a
  refusal of the boundary or the distance stage (`SPIRAL_NOT_STAR`,
  `FRONTS_NOT_REACHED`), never a silent gap. Open: the seeds of each piece
  come with the order stage (b2) or their own issue.
- Move a failed pick to the nearest point that passes: the design forbids it.
- Put the distance into `Refusal`: it changes the shared verdict type of
  each stage, outside the one stage of this step.
- Delete HELIX_SLOPE as dead code: an input reaches it.

**Cost to change later.** Low. Q9 (the final rule of the computed S)
replaces `computed` only; the check and the names stay.
