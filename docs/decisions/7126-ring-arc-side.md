## #7126 - 2D Pocket ring arcs stay on the cutter-centre side

**Decided:** fix the path, not the check. The Offset rings and Waterline
rings of a 2D Pocket (`pocket_emit`, and `pocket_avoid` with keep-outs)
fit their arcs on the cutter-centre area's side only (`ring_fit`, the
sided fit of #1579), as the 3-D levels already do (#5440). The side is
read at the first chord of a pass that has the area on one side only. The
verifier's gouge law and its allowance do not change, and the `Gouge`
finding keeps its form.

**Why:** a repro on main (a 3.3 x 2.1 mm "D" counter and a 3.0 x 2.4 mm
ellipse, a 1.5875 mm end mill, stock to leave 0) put the arc-fitted finish
ring 0.004 mm inside one tool radius of the wall: the two-sided fit lets an
arc pass a vertex by up to half the 0.01 mm fit tolerance toward the wall.
Zigzag, which posts no arcs, sat at 0. With a model chord excess of
0.0075 mm (a meshed letter wall) the law keeps only 0.0025 mm, so verify
held one move per level, and 0.00254 mm of stock to leave cleared it, as
the issue reports. So the finding was true (a 4 um overcut), and the path
was the thing to correct. With the sided fit the ring stays within
0.0003 mm (the sided fit's 1 um slack), and verify is silent (pinned by
`ring_arcs_in_a_small_curved_pocket_touch_the_wall_without_a_finding`).

**Dropped:** a depth on the `Gouge` finding (the issue's other option). It
changes a public warning type that many matches use, and it would only
explain a finding that the path no longer makes. It can be its own issue.
Also dropped: a looser gouge allowance for rings, which would forgive real
overcuts.

**Cost to change later:** small. `ring_fit` is one function in
`machining2d::arc_side`; going back to the two-sided fit is a one-line
change at each of its three call sites.
