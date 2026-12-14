## #6930 - G1 seam rule: a sharp crease inside one welded patch chains

**Decided.** The G1 seam rule of `feature::chains` (`feature/g1_seam.rs`)
joins two fragments of a crease whose facets lie in ONE welded patch, when
all of these are true:

- each fragment bends past `CREASE_DEG` (40 degrees), by the oriented
  test of the weld (`smooth_join`), stored as the new `TopEdge::sharp`
  bit. An unknown bend is not sharp;
- all four facets are in the same patch;
- the vertex has no third line (a real feature edge or another sharp
  in-patch crease);
- the turn is at most `CHAIN_TANGENT_DEG`.

A sharp in-patch crease now also counts as a line at a vertex for the old
two-patch case. This makes a vertex where such a crease meets a two-patch
crease a corner (the more careful reading).

**Why.** On a gentle ring (24-sided broach form, cambered sides), the
corner bend stays under 40 degrees near the caps. Thus the weld joins all
sides into one patch, and the corner fragments had no patch pair to
chain on. The pick showed each chord alone, against the #2209 law.

**Dropped.**
- Keep shallow bends as separate patches in the welder. This changes
  the patch model that faces, bands, names and picks use, for a chaining
  question. The risk is too wide.
- Join all tangent in-patch creases. A smooth tessellation seam would
  then chain into a pick. That is a wrong feature edge.
- Measure the bend from `Face::normal`. That normal is winding-independent,
  so a 30-degree and a 150-degree bend read the same.

**Limits.** The app also makes an in-patch crease pickable when the
source-face partition (#6582) splits it, also when it is tangent. The
geometry chains do not see the partition. Such an edge does not count as a
third line here, the same as before this change.

**Pin.** `crates/app/tests/feature_edge_g1_join.rs`,
`a_gentle_corner_ring_picks_each_corner_whole` (a mesh-level ring of 24, 16
and 12 sides built like the issue's construction; the 24-side STEP is not
committed: it is a 290k-facet read). The refusals are unit tests in
`feature/g1_seam.rs`.

**Cost to change.** One function and one bool. Removing the in-patch arm
gives back the split picks.
