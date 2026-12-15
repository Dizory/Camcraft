## #7035 - The crossing law reads a joint under a tenth of the gouge tolerance as one vertex where the walks only touch

**Decided.** The crossing law (a) of `verify` reads two chord ends that
stand within `VERTEX_SNAP_SHARE * chord_tol` of each other (0.1 x the gouge
tolerance: 1 um at the operation layer's 0.01 mm) as one vertex, and so as a
touch, when three conditions hold. Each end has a joined walk past it. Each
of the four rays out of the joint (to the chord's other end, to the walk's
far point) is longer than two reaches. The walks do not pass through each
other there: B's two rays lie in one sector of A's two rays. In all other
cases the law keeps its exact reading, and the 1 pm `CROSSING_TOUCH` law and
the #6233 rest law are unchanged. This relaxes a safety check, by at most
1 um at a chord joint.

**Why.** A zigzag 3D Pocket in a shop trial seated the end of one boundary
ring and the start of the next 0.573 um apart. The chord that left the later
ring crossed the first cut of the earlier ring 3 um (one level) and 30 um
(the next level) from that point. Both chords run over floor that both rings
already cut, so no uncut stock is crossed. The verifier held the post for
the two pairs. If B is moved by no more than the reach, both chords share one
vertex, and the law always read that as a touch. Where the walks do not pass
through each other, the crossing is an artifact of a displacement ten times
below any deviation that the gouge law accepts.

**Dropped.**
- Widen `CROSSING_TOUCH` (1 pm) to 1 um. That would also excuse an X-shaped
  pass-through at a near-shared vertex, and #1129 pins a crossing a micron
  through. Dropped.
- Fix the planner so that both rings share the exact point. The point comes
  from a region boundary that touches itself; the trial part is private and
  the cause in the region operations is not reduced to a public case. The
  verifier law covers each planner that produces such a joint. Not done here.
- A fixed reach in mm. The reach follows the verifier's own tolerance.

**Cost to change.** One constant and one predicate in
`crates/sim/src/verify/crossing.rs`, pinned by
`crates/sim/tests/gouge_laws/crossing_joint.rs`. The generator-side copy of
the law (`machining2d::arc_cross`, the adaptive plan check) keeps the exact
reading. It can only hop where the verifier now accepts, so generator output
does not change and no stamp moves.
