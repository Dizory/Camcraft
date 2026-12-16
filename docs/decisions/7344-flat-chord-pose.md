## #7344 - Rotary Flow: one straight chord across a flat, the tool normal to it, A held (slice 1)

### The pose law freezes on a flat and blends back to the radial beside it

Chosen: a new module, `rotary_flow_flat.rs`, holds a pose law that
depends on the station's azimuth only. Each flat F has its normal's
azimuth `phi`, and the span `[phi + lo, phi + hi]` of the ball-centre
line over it. On that span the pose is F's normal, a constant, so A
does not move. Over a blend of width `max(-lo, cap)` before the span
(and `max(hi, cap)` after it) the pose azimuth runs linearly from the
station radial to `phi`. Everywhere else the pose is the station
radial, bit for bit. `rotary_flow_frame::tool_axis` reads the law, and
the emitter (cut moves, plunges, retracts, indexes, the opening) and
the lead planner read `tool_axis` where they read `station_radial`.

Why:
- For a ball nose the ball-centre path does not depend on the pose.
  The stations stay as planned; only the tool axis changes.
- With a constant pose the swept ball keeps its height over the flat
  along the whole chord. A turning pose lifts the ball by
  `r (1 - cos(turn / 2))` mid-chord: 0.02-0.11 mm on the #7169 oval
  chords, 0.385 mm for one whole-flat chord with the 1/4 in ball.
- A pose that depends on the azimuth only is constant along a radial
  line. The radial plunge, retract and exit over a flat therefore hold
  one pose, and nothing else in the emitter has to change.
- The blend's slope is between 0 and 2 (the pose never turns back), so
  the law is continuous everywhere, and the walk can split any blend
  chord until its turn fits.

Dropped:
- The true section normal everywhere (the closest-point contact normal,
  projected perpendicular to the axis). On a round part it reads facet
  normals, not the radial, so every round program would move, and it
  jumps at sharp edges. A later slice can take it where it pays.
- A pose jump (a pivot in place) at the flat's ends. The guard charges a
  pivot's whole swing, and the walk cannot split a jump.
- A user option (radial or normal-to-section). Slice 1 changes no
  program that has no qualifying flat, so the option is not needed to
  keep round parts as they are. Slices 2-4 can add it when the law
  reaches leads and Guided.

### Which faces are flats

Chosen: the facets whose planes stand parallel to the axis (`|n . dir|
<= 1e-9`), grouped into near-flat faces: a facet joins a group when its
three vertices stand within `tol / 4` of the group's seed plane and its
normal within 0.01 rad of the seed's. A group is a flat when its
centre-line span is wider than `cap`, the radial turn whose blend drift
is `tol / 2` (the turn #7278 allows one chord). A flat whose blend zone
meets another flat's zone is dropped with it. The law is off with a
lateral shift or a lean (lead or lag).

Why:
- `cap` is exactly where the radial law starts to split a chord for its
  turn. A narrower face is already one chord under the radial law.
- Facets of a tessellated round face span a few degrees each, under
  `cap`. Chained near-flat facets of a round face deviate from a plane
  by `tol / 4` long before they span `cap` (for any ball smaller than
  the part), so no round face freezes.
- Two zones that meet are a corner (a square or hex bar). The pose must
  swing from one normal to the next there, which needs its own law and
  an A-rate cap (slice 2).
- A shift moves the centre off the radial line, and a lean turns the
  pose off its base; both need their own proofs. Slice 1 keeps them
  radial.

Dropped:
- Detecting flats from each pass's own stations. The walk spaces the
  stations unevenly along a flat (below), and a pass sees only part of
  a face. The mesh is read once per operation.

Cost to change later: the law is one module and one `Option` field on
`Basis` (`flats`, `None` everywhere except Rotary Flow).

### The walk reads the same law (the blend proof)

Chosen: `chord_turn_fits` (#7278) reads `tool_axis` at both ends of a
chord, so the walk splits every blend chord until its pose turn fits
`tol / 2`. `prove_path` does not change.

Why: the blend turns the pose up to twice as fast as the radial. A
chord that the radial test passes can turn the pose more than the
guard allows (pinned: a 2.5 mm chamfer beside a flat, 5.6 degrees of
radial turn, about 11 degrees of pose turn). The walk and the emitter
must read one law, or the guard refuses.

### A frozen chord reads its deviation off the chord, and frozen runs join

Chosen: on a chord whose two ends stand on one flat's frozen span,
the walk's deviation test reads the midpoint station's distance off
the chord (`chord_dev`), not off the chord's midpoint. After a flow
pass is walked, each run of frozen chords joins into one chord
(`Framed::merge_frozen`) when every station between stands on the
same flat's span and within `tol` of the joined chord, and the joined
chord's swept ball keeps the walk's own `r + tol / 2`.

Why: the pass blends its stations in `(theta, v, rho)`, so on a flat
the stations stand on the flat's offset line but unevenly spaced along
it. The midpoint read split a straight chord for its spacing alone
(18 pieces per flat on the stadium fixture). The walk also halves its
knot spans, so a flat between two round stations comes out as a few
frozen pieces (6 per flat on the stadium). Joining them gives the one
chord the issue asks for. The deviation is still the walk's `tol`, so
no accuracy is spent.

Dropped:
- Point-to-segment deviation for every chord. It is the truer read,
  but it moves every round program.
- Joining in the spiral, its seam crossing and the spiral ramp. They
  hold the frozen pose too (one A), but may keep a few pieces per flat.
  Slice 3 takes them with their own pins.

### Stacked on #7278

The law plugs into `chord_turn_fits` and the `Framed` walk of #7278,
so this branch starts from #7278's head (d76813e91). #7278 stays the
radial-law safety net everywhere the law does not freeze.
