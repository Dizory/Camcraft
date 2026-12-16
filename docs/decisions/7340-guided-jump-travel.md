## #7340 - Rotary Guided reads its jump law over the travel along the cylinder

**Decided.** The Rotary Guided jump law has one test,
`rotary_guided_stop::steep`. A step is steep when its radius change is
more than the ball radius and more than twice the pass's travel along
the cylinder. The travel is `hypot(dv, rho_mean * dphi)`: the axial
travel and the pass's turn about the axis at the mean radius of the two
centres (`rotary_guided_stop::travel`). The turn comes from the twist,
`Twist::phi`, at each axial station. The pass offset cancels in the
difference. All three readers use the shared test:

- `guard_row`: neighbouring grid stations;
- `refuse_window_jump`: walked centres within half a ball radius of
  axial travel, as before;
- `stop_at_steps`, the #7176 end stop.

The refusal and note texts do not change. A refused or stopped step is
still more than the ball radius.

**Why.** The law exists to catch a guide that does not follow the flutes
(#6461 decision 7). It is not a gouge guard. Gouge safety comes from the
push-out, the contact guard and `prove_path`, and none of them change
here. A twisting pass travels mostly around the part. On the reporter's
oval at a 100 mm lead, its radius changes 3.9 times its axial travel over
the flats. Along the cylinder the change is only 1.43 times the travel, a
57-degree climb. That is below the equator and below the law's own 63.4
degrees (a change of r within r/2). The axial law refused leads of 100
to 150 mm as "a flight or a flute". The exact section profile breaks the
axial law too, so a denser grid would not help.

**Unchanged by construction.**
- A straight guide: the turn is exactly 0, the travel is the axial
  travel, and the grid stations stand at most half a ball radius apart.
  The bound is then exactly the ball radius, as before.
- A round part: its radius does not change, so nothing is steep.
- `refuse_window_jump` still stops reading at half a ball radius of
  axial travel. Travel along the cylinder is never less than the axial
  travel, so the window still holds every pair it read before. Only the
  bound inside the window changes, and only for a pair that turns.

**Dropped.**
- Changing only `guard_row` and the window. In the prototype,
  `stop_at_steps` still read the axial law and stopped 150 pass ends
  mid-part as "steep end face". Most of the oval was left uncut. All
  three readers must use the same law.
- The centres' own azimuth as the turn. The centres stand on the pass's
  radial at `phi(v) + offset`, so the twist gives the same turn. The
  twist also gives exactly 0 for a straight guide, so the result stays
  byte-identical. An `atan2` read of each centre does not.
- Dropping the `max(r, ...)` floor (steep when the change is more than
  twice the travel alone). A step lower than the ball radius is never a
  flight, and a square end face or a shoulder would stop or refuse
  earlier. Mutation-pinned.

**Known effect.** A fall along an end face that turns with the pass is
followed further than before. This is #7215's slanted stadium end under
a 400 mm helix: 3.18 mm over 1.63 mm of travel, a 63-degree descent. The
pass now rides it, and it stops at the steep step past it instead of
beside the face. That test now pins this. After this change no fixture
reaches the walked-window `Flank` stop (`walk_pass`, `RunFail::End` from
`refuse_window_jump`). The code is unchanged. The contact-guard path
into the same branch is still pinned (`ends::an_angled_end_beside_the_ball_...`).

**Cost to change later.** Small. The law is one function. A different
bound (another angle, or another travel measure) changes only `steep` or
`travel`. Their unit tests and the `leads` suite say what moves.
