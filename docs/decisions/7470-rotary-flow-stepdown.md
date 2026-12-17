## #7470 - A radial stepdown on Rotary Flow, skipping air

**Decided.** Rotary Flow takes an optional `stepdown` (mm, radial) and an
optional `max_passes`. With no stepdown, nothing changes: the generate arm
calls `rotary_flow_leave` as before, so the NC is the same bit for bit. With
a stepdown, the arm calls `rotary_flow_ladder`
(`motion::multiaxis::rotary_flow_ladder`). It plans the same flow pattern
once per level, deepest level last, and joins the levels on the clearance
cylinder.

- **The level law.** Level `k` of `n` (0 at the top) leaves an allowance
  `a_k = s + (n - 1 - k) * stepdown`. Here `s` is the operation's own stock
  to leave (#7409), so the last level is the operation as it is today. Each
  level is #7409's grown-ball plan: the kernel plans with a ball of radius
  `r + a_k`, and `lay_down` puts the real ball's tip on the planned centre.
  So the centre drop, the pass builder and the swept-ball guard of level
  `k` all read the part grown by `a_k`. One law, already pinned, serves
  every level.
- **The top of the ladder** comes from the setup's stock: its outer radius
  `R` about the axis the operation turns about (stated or fitted), as
  Rotary Offset reads it (M13.8). The depth to clear is `D = R - rho_low`.
  `rho_low` is the lowest part radius under the last level: each ball
  centre's radius about the axis, less `r + s`. That is a lower bound for
  the surface it touches. Then `n = max(1, ceil((D - s) / stepdown))`. So
  the top level sits at most one stepdown inside the stock's outer radius,
  and the levels step in by the stepdown down to `s`. A level that meets no
  stock is dropped (below), so a generous `D` costs only planning time.
- **Max passes** caps `n`. A ladder that needs more levels than the cap is
  refused by name ("needs N levels ... raise max passes or the stepdown").
  It is not squeezed into fewer levels. Fewer levels would make the top
  level cut deeper than the stepdown, and the user asked for the stepdown.
  A ladder of more than 200 levels is also refused, as Rotary Offset's
  pass budget does.
- **Air: against the blank only (the first slice).** A feed move on a level
  is air when the real ball, swept along it, stays outside the setup stock.
  The test reads the stock as its enclosing cylinder about the axis (radius
  `R`, the stock's farthest vertex). A move is air when
  `min over the move of the centre's distance to the axis - r - drift > R`.
  - `drift = r * (1 - cos(theta / 2))` bounds how far the controller's
    interpolated ball leaves the chord between the two centres (the guard's
    own `axis_drift` law).
  - `theta` bounds the turn of the pose: the turn of the two station
    radials, plus `2 * (|lead| + |lag|)`. The lean law keeps each pose
    within `|lead| + |lag|` of its radial.
  - The distance from a straight chord to the axis is read exactly: a chord
    dips toward the axis between its ends.
  - An arc is never air. Arcs come only from the spiral styles, which a
    stepdown refuses (below).
  - The flutes above the ball stand further out along a pose that leans
    less than 90 degrees from the radial, so they clear too.
- **Why the blank, and not the in-process stock.** The stock left by the
  earlier levels and by the setup's earlier operations always lies inside
  the blank. So "misses the blank" implies "misses the in-process stock",
  and the blank test can never skip a span that has stock on it. It skips
  less air than an in-process reading would: the deeper levels still feed
  where an earlier level already cut, and a box blank's corners read as
  stock. A cylinder blank (the user's case) is read exactly. Reading the
  in-process stock needs a carved-stock query in the kernel, and the setup
  operations' simulated stock in the generate arm. That is the named
  follow-up below.
- **Air spans and dropped levels.** Each flow pass is cut into spans: the
  runs of moves that are not air. A pass with no span is not cut. A level
  with no span is dropped, and the notes name it. The notes give the level
  count, the stepdown, each level's allowance, and the air the ladder
  skipped.
- **The link between spans** is the kernel's own Lift link, as between two
  passes: a feed retract along the radial to the hop cylinder, a rapid
  index on that cylinder, and a plunge along the next span's radial. It is
  never a feed through stock. With a stepdown, the hop and clearance
  cylinders are raised, where needed, to clear the stock: the ball centre
  stands at least `R + r` plus two chord budgets (the index's own sagitta)
  off the axis, and the deepest level's grown ball clears the part. The
  note says so. A rapid then never meets the blank. Levels join with a
  rapid index on that clearance cylinder.
- **The spiral styles are refused with a stepdown.** A spiral keeps the
  tool in the cut across passes, so the passes cannot be split into spans.
  "Rotary Flow: a stepdown needs the Lift link style" is the refusal, and
  the Lift style is the way back. The tangential leads (#6762) still apply
  at every Lift hop.
- **Each level is proved against its own surface.**
  - In the kernel, level `k` is planned and proved by `prove_path` with the
    ball grown by `a_k`: against the part offset by `a_k`. It is not proved
    against the bare model.
  - Verify's radial field law (`sim::verify::rotary_hits`) carves the stock
    move by move with the real cutter. It judges each move's shank and
    holder against the stock that every earlier move left: the earlier
    levels of this operation included. So the shank and holder check of
    level `k` reads the stock left at level `k`. Where the levels cover
    the stock, the shank above a short flute no longer meets it. On the
    test bar, a 2 mm flute in 4 mm of stock strikes on fewer than half
    as many moves.
  - Two limits remain, and verify names both and blocks the post:
    - Stock that no level covers (beside a band that does not wrap the
      whole part) stays at full height. A deep level's shank meets that
      wall as a full-depth pass does.
    - Next to a concave shoulder, the offset surface of a large
      allowance stands proud of the flat run, so the level below it
      cuts a little more than one stepdown radially there (0.13 mm more
      at a 1 mm stepdown on the test bar).
    A radial cylinder floor per level (Rotary Offset's rho law, the
    ball centre held outside `R_k + r`) would bound the radial depth
    exactly. That is a follow-up, below.
  - The envelope law (f) reads `ball_leave = s`, the last level's
    allowance. Every roughing level stands further out, so it judges the
    whole ladder.
- **The stock the arm reads** is the job's own stock reading
  (`stock_facets`): the setup's stock mesh, or the carried stock where the
  setup carries one. A stepdown with no stock is refused by name: the
  ladder has no top to read.
- **The door.** A stepdown that is not finite or not above 0 is refused by
  name ("stepdown must be greater than 0"), and so is a max passes below 1
  ("max_passes must be 1 or more"). The refusal is at the command, in MCP,
  in the project reader and again in the kernel.
- **File, digest, MCP.** The keys are written only when set, so an old
  project resaves byte for byte. The staleness digest adds bytes only when
  a value is set. MCP takes both fields through the generic params patch.
- **Shaped for Guided and Parallel (#7471, #7472).** The level law, the air
  test and the level join live in their own modules (`rotary_ladder`,
  `rotary_flow_air`). They read only an axis, a stock radius, a ball and a
  list of allowances, not Flow's params. The Flow-specific part is the
  span split in the pass family (`rotary_flow_family`).

**Dropped.**
- Reading the stock left by earlier operations now. This is the named
  follow-up: "Rotary Flow stepdown: skip air against the in-process stock
  of the setup's earlier operations and of the earlier levels". It needs
  the setup simulation in the generate arm and a carved-stock query in the
  kernel. The blank test is the conservative first version, and it is
  safe as it stands.
- A per-station radial profile of the blank, to read a stepped or box
  blank tighter. That is the same follow-up. The enclosing cylinder is
  conservative.
- A radial cylinder floor per level in place of the pure offset level
  (second follow-up: "Rotary Flow stepdown: hold each level outside its
  radial cylinder, so no level cuts more than one stepdown next to a
  shoulder"). The issue asks for offset levels with #7409's law and
  guard, and this PR keeps to that. Verify blocks the cases where the
  difference reaches the shank.
- Squeezing a ladder that needs more levels than max passes. That would
  cut more than the stepdown on the top level, silently.
- A spiral style on the roughing levels with Lift spans. That mixes two
  link laws in one program. A finishing operation with the spiral after a
  stepdown roughing operation does the same job.
- Planning all the levels in one emitter with a per-level tip radius. That
  would split `r` across about thirty kernel sites, the split #7409 also
  dropped.

**Cost to change later.** The in-process stock reading replaces the air
test's body (one predicate) and adds a stock argument. The ladder, the
links and the file are unchanged. Guided and Parallel need their own span
split, but they reuse the level law, the air test and the join.
