## #7027 - A bore of the plate's counterbores stays inside the step and the wall

**Decided.** Three readings were calling a matched 6 mm bore a gouge. Each
excuse is measured. A path that crosses the counterbore wall or the step
annulus still holds the post.

The solid law, for a containment op that names its hole's radius and
floor, excuses a facet that is a round wall strictly inside that hole,
on or above the floor, with its normal toward the axis. That facet is
the coaxial opening the cutter covers. The hole's own wall is not that
opening. A flat, a floor, a boss, and a facet below the floor still hold
the post.

An XY arc is swept as chords with the tool widened by their sagitta, and
a coarse vertex stands inside the declared radius. On the declared wall
that widening and that inset are excused together, and only when every
vertex the widened tool reaches stands within the wall sagitta of the
declared radius, on or above the floor, and the facet's own sagitta
about the axis is at most that. The gouge allowance is still added, so a
tool that passes the declared cylinder by more than the allowance holds
the post.

The region law keeps #5189's drop of a loop inside an airy hole. A round
wall is that opening only when it sits at least 0.75 mm inside the
declared radius. A wall closer than that is the hole itself: the model
hole declared 0.5 mm large keeps the loop under its floor. A silhouette
that dips into an airy hole is not the wall: each dipped run is replaced
by the declared circle, sampled so the chord stays under 0.002 mm. A
declared rim is drawn to the same sag. A merged rim is read at the
tightened floor, and 0.005 mm of sag plus the arc trace's 0.001 mm pad
was inside that floor.

**Cause.** On `interface_plate_y.step`, after a flip about X, a 6 mm bore
of the eight detected 9 mm x 5 mm counterbores finishes on the step and
inside the wall. Before the change the isolated bore reported
`Warning::Gouge` at moves 7, 8, 9, 18, 19, 20 and 42. None of them
crossed the wall or the step (`past_wall` 0, `past_step` 0).

Moves 7, 8, 9, 18, 19 and 20 were region flags on holes (6, 20) and
(38, 20). The silhouette dipped to about r 4.005, and after that dent
was sealed the declared rim still stood at r 4.495. The union had merged
those rims into the silhouette, so they were read tightened. The arc pad
then put the tool 0.0009 mm inside the tightened floor. Sag 0.002 leaves
the rim at r 4.498, outside that floor.

Move 42 is hole (38, 56), solid law only. The flute meets coarse
triangles on the 9 mm wall. The real tool entered them by about 0.0055
mm and the arc sample added 0.002 mm, against a tightened allowance of
0.005 mm. The vertices the tool reaches stand on the declared radius.
The path does not cross the wall.

**Why.** The declared hole is the counterbore the op is finishing. An
inward round wall inside it is the opening. A vertex of the hole's own
wall that the coarse mesh places inside the declared circle, and the
chord widening that encloses the true arc, are not a cut past that
circle. Requiring the reached vertices to sit in the wall band leaves a
boss, the opening and a flat on the old law.

**Dropped.** Raising `WALL_SAG` (a coarse flat would pass). Widening
`opening_inside` (the hole's own wall would pass). Putting the rim sag
back to 0.005 (the tightened floor flags it). Treating every hit inside
the declared cylinder as air.

**Cost to change.** The opening predicate and the arc-wall inset in the
solid law, the silhouette seal beside the region predicate, and the rim
sag budget of 0.002 mm. `HoleAxis::vertical` still excuses no opening.
A D-bore flat and a boss still keep their loops.
