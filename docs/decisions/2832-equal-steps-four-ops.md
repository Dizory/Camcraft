## #2832 - Equal depth steps on Face, Trace, Engrave and Trochoidal Slot: the operation's own `equal_steps` field

**Question.** #2012 put the equal-steps ladder in `links.approach.equal_steps`. Face (staged), Trace, Engrave and Trochoidal Slot step down in depth but have no `links` object, so they could not save the mode. Where does their parameter live?

**What was decided**

1. Each of the four kinds has its own field, `equal_steps: bool`, beside its `stepdown` (`OpParams::{Face, Trace, Engrave, TrochoidalSlot}`). Off is the default.
2. The project file key is `equal_steps`, at the top level of the operation's params object. It is written only when on. A file without the key is the remainder ladder, so each earlier file reads and saves as before and there is no file version step (the rule of `blend_turns`, and of #2012's own key).
3. The mode stays one function. The app sends the stepdown through `machining2d::equal_stepdown(top, bottom, stepdown)` before it fills the generator's parameters (`OpParams::ladder_stepdown`, which now reads the kind's own flag or the approach's). The generators and the level law (`cut_levels_under`) do not change, and `crates/motion` is not touched.
4. `OpParams::equal_steps()` is the one reader of the mode for all kinds: the kind's own flag on these four, the approach's flag on a kind with links.
5. Face reads the flag only when it is staged (Top Z and a stepdown). The span is Top Z down to the adjusted Cut Z. The page shows the row only for a staged Face, and "Stage down to Cut Z" off clears the flag with the Top Z and the stepdown.
6. An edge-follow Trace (#6509) steps its depth under the edge, not Top Z to Bottom Z. Its span is that depth: `equal_stepdown(depth, 0, stepdown)`.
7. The stamp writes one byte (the approach's own `0xC9`) at the end of the kind's digest, only when on. Each earlier operation keeps its stamp.
8. The MCP `edit_operation` patch is `{"params": {"equal_steps": true}}` on these kinds. The patch goes through the file mirror, so it needed no MCP code.

**Why**

- The issue asks for a saved parameter on each of the four operations, with undo, a project key and an MCP field. A field of `OpParams` gets all three from what is there: `EditOperationParams` swaps the whole params value, the file mirror writes it, and the MCP patch is a merge over the file mirror.
- The default must not move posted G-code. With the flag off the stepdown reaches the generator as the same float, so each golden file and each saved project keeps its bytes.
- One function for the mode keeps one level law (#2012, point 3). The bounds are the function's own: the same number of levels as the remainder ladder, the last level at the bottom, no step over the stepdown.

**Considered and dropped**

- **Give the four kinds a `links` object.** `Links` also carries the level and pass links, the transition, the approach distances, the feed-start height and the compensation mode. These kinds read none of them. Each would need a refusal or a hidden row, and a `links` key in their files would promise behaviour that is not there.
- **A new shared `ladder` object (`{ stepdown, equal_steps }`) on all depth-stepping kinds.** It is the tidier shape, but it moves the `stepdown` key of every kind and needs a file migration and a version step. That is a refactor of #2012, not this issue.
- **A flag in the motion crate's parameter structs (`FaceParams`, `TraceParams`, `TrochoidParams`).** The generators read the stepdown only to build the ladder, so the app can hand them the ladder's stepdown. A flag there would change `crates/motion` for no new behaviour and would add a second place that reads the mode.
- **A file version step.** An older build that opens a file with the key on ignores the key and cuts the remainder ladder: the same bottom, the same number of levels, no step over the stepdown. That is the safe side, and it is what #2012 chose for its key.

**Cost to change later**

- Moving the flag (for example into a shared `ladder` object) is a file migration for the files that have the key on, plus the constructor sites of the four variants (about 320, most of them tests, edited by a script in this PR).
- The four variants got a new field, so each literal of them in the tree names `equal_steps`. A branch that adds a new literal of one of these variants needs the field after it merges with this one; the compiler names the place.

**Pinned by**

- `crates/app/tests/equal_steps/four_ops.rs`: the levels of both modes for each kind (stock top at Top Z, and stock over Top Z), nothing under the bottom, no step over the stepdown, undo, the file key only when on with a byte-for-byte round trip, the stamp, and the MCP field.
- `crates/app/tests/sketch_engrave_trace/edge_follow.rs`: `the_edge_follow_passes_read_the_ladder_mode`.
- `crates/ui/src/egui_app/tests/equal_steps_rows.rs`: the row on each page.
