## #4895 - The load limit is checked two times, by construction and on the material

**Decided.**

- The construction reading: the guide stage checks the step between turns
  (3600 rays from S for the spiral), between fronts (along the gradient of
  g) and between rings or rows. The hairpin stage checks g <= rho on each
  move.
- The material reading: the load stage simulates the cleared area on its
  raster (`crates/pathkernel/src/load/law.rs`) and reads the radial depth
  of new material for each cutting move. The limit is the step; as a
  contact angle, `acos(1 - step / R_tool)`.
- A reading above `step x (1 + PLAN_TOL)` outside an exempt place is a
  refusal (`LOAD_OVER`). A 180 deg cut outside a named slot is
  `FULL_WIDTH_SLOT`.
- Exempt: the finish lap, and the corner places (the disc of one tool
  radius about a concave corner of the clearing boundary). An exempt
  reading is a note with its place. This is the meaning of "corners" in
  decision 8 (Q16).
- The law suite reads both again on the plan after the fit stage.

**Why.**

- Decision 8 of #4895: the planner refuses a plan that breaks the limit.
  In K0 revision 2 an over reading was only a note (law L6).
- The construction reading is exact and cheap. It catches an error of the
  geometry (a wrong N, a return ahead of its front).
- The material reading does not trust the guide. It catches what the
  construction misses: a link, a turn-back, an entry, a corner.
- The raster misses thin slivers (#4615, #4636). The construction reading
  covers that weakness.

**Dropped.**

- The material reading only: it misses slivers, and its error hides a
  wrong step count.
- The construction reading only: it trusts the guide that it checks.
- A note in place of a refusal: decision 8 forbids it.
- A wider corner place (for example two tool radii): it exempts cuts that
  are not in the corner. A corner place only at the corner point: the
  engagement rises before the tool reaches the point.

**Cost to change later.** Medium. The refusal moves the readings of each
operation at step 3 or later. A stage PR lists them.
