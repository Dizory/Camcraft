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

**Shallow source-face lines (review fix).** When the bend stays under
40 degrees all along, the source-face partition (#6582) alone makes the
crease a pick. The pick graph now lists the source faces of each pickable
crease inside one patch (`FeatureGraph::sides`, `feature::SourceSides`),
and `feature::chains_in` joins two such pieces when they are in the same
patch and bound the same two source faces, under the same two-lines and
turn rules. A seam inside one source face, a crease the pick does not show
(unknown bend, coplanar), another face pair, a branch, and two touching
solids never join. An unsorted list counts as no list.

The trail walk of `chains` takes a line inside one patch (sharp, or a
listed source line) only along its seam pairs: it never goes on from one
into another edge, and no other edge walks into one. Why: on a shallow
band the band rule already puts the whole band into one component, and
the walk takes the straightest turn in a component. Without this it ran
straight through a branch that the seam rule had refused (pinned by
`a_third_source_face_makes_a_corner_on_the_shallow_line`, which failed
before). Dropped: stop the walk only at refused vertices. A walk that
arrives over a tessellation seam could still enter the line there, which
mixes non-pickable edges into the pick.

A joined chain has a new id, which only the same sides find. Thus every
resolver that has the world reads a picked chain through
`pick::resolve_chain_of`: it takes the sides from the entity's shared pick
graph (`pick::chain_sides`), and the chain memo keys on them. The run
pickers of the boundary picks use the runs of the same chains. Sides are
used only when the graph's features are the caller's features, so they
never index another mesh's edges. A one-edge pick, and every chain that no
source line joins, resolve the same with and without them.

The same sides reach the two other places that name a chain id. The
stale check (`stamp_stale`) lists the chain ids with them
(`revision::chain_ids_in`), so a joined pick is not reported gone. The
re-import follow (`source_chains::ChainRevision`) builds both revisions'
chains and runs on `feature::source_sides` of its own record and pickable
edges: the one rule that the pick graph uses too. The re-import summary's
id diff (`revision::between`) still counts chain ids without sides. It
resolves no pick and only reports.

**Dropped (review fix).**
- Put the source faces into `Features`. `Features` is cached by facet
  content, and one mesh can carry other source records. This changes the
  topology cache key for a chaining question.
- Keep the pieces split and store one pick per piece. The pick would not
  be one feature edge (#2209), and the reviewer's probe counts chains.
- Pass the partition, not the list. The resolvers would repeat the pick
  rule (`is_feature_edge`); the list is that rule's own answer.

**Limits.** A stored pick of one piece of such a line (made before this
change) still resolves: it is a one-edge id. It stays one piece; a new
pick takes the whole line.

**Pin.** `crates/app/tests/feature_edge_g1_join.rs`,
`a_gentle_corner_ring_picks_each_corner_whole` (a mesh-level ring of 24, 16
and 12 sides built like the issue's construction; the 24-side STEP is not
committed: it is a 290k-facet read). The shallow source-face class is in
`crates/app/tests/feature_edge_g1_join/source_join.rs`: the reviewer's
24-side ring under 40 degrees and the 18.4-degree band, the refusals, and
the world round trip of a joined pick. The rule's refusals are unit tests
in `feature/g1_seam.rs`. The stale check is pinned by
`stamp_stale::tests::a_joined_source_line_pick_is_not_reported_gone`, and
the follow by `source_face_picks::a_joined_shallow_source_line_pick_follows_a_reimport`
(`crates/app/tests/operations`). Each pin fails when its route reads no sides.

**Cost to change.** One bool, one list on the pick graph, and one
resolver helper. Removing the in-patch arms gives back the split picks;
the resolvers then read the features alone again.
