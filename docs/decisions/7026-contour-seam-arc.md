## #7026 - a contour seam inside a corner arc cuts on that arc

**Decided.** The warnings were real, and the generator was wrong. On the Y
interface plate, the seam of each outside contour level is on the corner arc
about the sharp model corner at (44, 0). The arc fit walks the ring from the
seam. Thus the last piece of that arc, from the seam to (44, -6), was one
chord, too short to fit. That chord came 0.0050 mm inside the 6 mm cutter
radius at the corner (its sagitta, `seam_arc_tests` and the plate test
`plate_outside_contour_keeps_the_radius_at_its_seam_corner`). The verifier
convicted it at each level where the wall stands (z 13, 11, 9 and 7); the
level at the model top (z 15) gave no warning. Now
`keep_cut` (`tab_bridge.rs`) reads the ring's last arc run across the seam
(`seam_arc::wrap_seam`). When one circle holds that run and the first
chords, with the same both-direction test as every fitted arc
(`arcs::arc_over`), the first chords become one arc on that circle.

**Why.** The fix is in the generator, not in the check. The verifier read
a real deviation: the path came inside the cutter radius at a sharp corner
of the part. To forgive it would weaken a gouge check. This change does not
touch the verifier, and it does not establish which of its laws fired.
The arc is no new geometry: the polygon's vertices already lie on that
circle, and every other piece of the same corner was already cut as an
arc.

**Dropped.** (1) Move the seam off arcs: it changes the lead placement of
every ring and still leaves a chord where a pick lands on an arc. (2) Offset
the polygon chords outward: a change of the shared offset stage for one
seam piece. (3) Exempt the seam piece in the verifier: that weakens a gouge
check.

**Guards.** The wrap applies only to a whole closed ring (a tab window's
open keep is unchanged), only when the walk ends on an arc, and only for
leading chords that one circle holds within the fit tolerance in both
directions and in the ring's own sense. A leading vertex off the circle (by
0.02 mm, toward the part or the air) or a straight first move stays a chord
(`a_first_vertex_off_the_corner_circle_stays_a_chord`,
`a_seam_at_the_end_of_a_corner_arc_keeps_its_straight_first_move`).

**Cost to change.** Low. A scoped salt (`stamp_7026.rs`) makes every saved
2D Contour cache read Stale once. To remove the wrap, remove one call in
`keep_cut` and bump the salt again.

**Examples.** The 2D Contour caches of `contour-tabs.camproj` and
`first-router-part.camproj` regenerate to the same path on main and on this
branch, so only their stamp lines change. The Contour caches of
`guide-workholding.camproj` and of the 810M tester kit `air_cut_vmc200.camproj`
regenerate to a different path on this branch (the kit's seam piece is now
an arc). Their stamps are left alone: they read Stale once and clear on
regenerate, as the #3704 law asks; a new stamp on an old path would hide the
change.
