## #7693 - Select all on a many-face part stops freezing the window

**What was decided.** The freeze had two halves, and each got its own fix.

*The click frame.* `geo_pick_toggle::select_all` narrows a refused whole
set with `SetOperationGeometry::pick_filter` + `PickFilter::accepts`
(`crates/app/src/commands/operation/geometry.rs`) instead of building one
`SetOperationGeometry` per pick. The filter resolves each named entity
once (its `Features`, its face-id set, or its sketch data) and then
answers the same question `valid_pick` answers - does this entity still
hold that feature - with no world lookup and no `Operation` clone per
pick. The one command the narrowed list is queued as still runs the whole
gate set, once, on the final set.

The rest of the path went linear too: `pick::all_pickable` dedupes with a
`HashSet` keyed on `(entity, feature)` instead of scanning its own output
(`crates/app/src/pick/feature_sel.rs`), the command's own dedupe is one
`HashSet` (`geometry.rs`), the face check in `valid_pick` reads
`model::face_ids` - a per-feature-set memo, the same Weak-keyed shape as
`chain_memo` (`crates/app/src/model/face_memo.rs`) - and the stitcher
indexes its runs by `(entity, chain)` and reuses one `in_seq` buffer
instead of scanning every run per pick and allocating per ring start
(`crates/app/src/operation/stitch.rs`).

*The frame.* `State::geo_chips` read the whole world per pick on every
frame: `model::find_by_name` per pick, `model::features_of` per pick, the
stitch walk, the rotary group walk. It is now built only when its input
changes and read from a cache on every other frame
(`crates/ui/src/geo_chip_cache.rs`, held on `State::frame_cache`, one slot
that is replaced, never a table that grows). The key is the input: the
pick list, the operation kind (`std::mem::discriminant` - the rotary
group walk behind a chip's side name), the display unit, and the two
revision counters the world's own writers bump - `model::geometry_revision`
(every `set_facets` landing and every `set_rev` restore) and
`model::model_revision` (`spawn` and `remove`) - plus the document edit
revision for the writes that are none of those (a DXF profile's data is
replaced by nine separate `schema::Sketch` writers, and a rename touches
no geometry). The revision counters are the true input; the edit revision
is the catch-all that the sibling issue-card caches also carry, never the
key on its own.

**Why.** The maintainer's measured complaint was an OS "not responding"
on a part with many faces. One command build per pick multiplied the
dedupe, the O(F) pick check, the sketch and height gates and - worst of
all - the area gate, which builds the picked region, by the number of
picks. The linear answer is to ask the cheap question once per candidate
and let the single queued command judge the set it is given.

**Counters and pins.** Two new counters, both in the style of
`model::chain_walks`: `model::name_scans()` (every `find_by_name` walk)
and `SetOperationGeometry::accepts_calls()` (every accept test). The pins
live in `crates/ui/src/egui_app/tests/selection_frame_cost.rs` and assert
counts, never clock times: a grid of pockets in three sizes, with an
operation that refuses the whole set (2D Pocket: one accept test per
candidate, at most one name lookup per candidate, the floors kept and the
walls dropped) and one that takes it (2D Contour: no accept test beyond
one per candidate, the same lookup bound). The chip list has the rule's
two halves as well: a still frame builds nothing, and a changed pick or a
geometry landing builds once.

**One lookup per body, not one per pick.** The linear fix left the press
paying three name lookups for every candidate, and the pin says at most
one. All three were the same mistake in three walks, and each is now
hoisted: the build's `valid_pick` loop resolves each body once and checks
every pick against that entity (`geometry.rs`, `valid_pick_on`), the
routing walk does the same (`operation/selection_picks.rs`,
`route_picks`), and the pick label is read from the entity the walk
already holds (`pick::geo_label_on`) instead of resolving the name again
inside `geo_label`. The drive-chain walk (`operation/selection_chains.rs`,
`drive_chains`) got the same hoist, so the kinds that ride picked edges do
not reintroduce it. Nothing about the verdict changed: every walk asks the
same question of the same entity, resolved once. The pin's bound stays as
it was - one lookup per candidate at most - because the press now spends
about a dozen for a whole part, and the doc records that the remaining
lookups are per body (the body walk, the operation, one per body in each
walk), never per pick.

**The last two walks were one function.** After that hoist a press still
spent two lookups per candidate - 1022 for 506 candidates on the 10x10
pin's grid, with the stitcher, the routing walk and the label already one
per body. Both were `sketch_model::source_profiles`, which asked "does
this pick's entity wear a DXF profile?" with a name lookup per pick, and
one press asks that question more than once: the command's sketch gate
(`source_problem`), the area gate's sketch question
(`area_sketch::is_sketch_area`) and the chain-row reconcile
(`contour_chain_rows::has_profile` via its `selected`/`has_profile` pair).
The answer depends on the name alone, so it is now read from one map per
walk (`sketch_model::is_profile`), and `source_problem`'s own "is every
pick a profile" loop reads that same map instead of resolving each pick
again. Nothing about the answer moved: the same list, in the same order,
with the same first offender named, so every predicate that asks the
question gets the verdict it got before - for one lookup per body instead
of one per pick. The pin's bound stayed where it was, one lookup per
candidate at most, which the press now meets with about a dozen lookups
for a whole part.

**The stitch run's chain id went.** The run index added by the linear fix
is keyed by `(entity, chain)` and is what dedupes picks into runs, so the
`Run` struct's own `cid` field was written and never read; clippy said so
and the field is gone rather than kept for a reader that does not exist.

**Deliberately not done.** No `ScrollArea::show_rows` virtualisation of
the chip list: with the list cached the rows cost a read, and virtualising
would change the drawn UI, which this fix must not. No change to the
stitch algorithm itself beyond the map and the buffer: the greedy
first-match walk, its ambiguity refusal and the cross-entity law are
untouched, so no selection can stitch differently. No `push_loop` rim
set: its `rims.contains(&canon)` dedupe is quadratic in the ring count
and would be the next thing to look at, but it costs one walk per region
build, not one per pick. No virtualizing of the pick list either.

**The narrowing keeps the old verdict.** A pure `valid_pick` filter would
have kept vertical walls too, and the narrowed command would then refuse
the whole set - a select-all that selected nothing. So the filter also
asks the pick door's own question about a face, once per entity:
`operation::face_door` names the rule (a pocket family op refuses a face
that projects to a line seen from above; a 2D Face op wants a floor within
`FACE_TILT_MAX_DEG`), and `PickFilter` keeps the face ids that pass it in
the same pass that collects them. A vertical wall is dropped exactly as a
per-pick command build dropped it.

**The risk accepted.** The door's verdict is read from the face's own unit
normal in the model's frame, while the full walk reads the plane it
projects into: for a part whose placement is not identity in Z, a face
that stands vertical *after* the turn can be judged the other way. The
consequence is bounded and visible - if the filter keeps a face the door
would refuse, the one queued command refuses the set by name and nothing
is selected; if it drops one the door would take, the user re-picks it
with a click. No silent wrong selection follows either way, and the
command still judges the entire set before anything lands. The other
accepted risk is the mirror's own drift: if the door's rule changes, the
mirror in `face_door` has to follow, which the comment on it names.
