## #6887 - the UI operation draft starts from the app seed

**Decided.** `OpUi::default()` no longer keeps its own `OpParams::Face`
literal. Its `params` field is `operation::seed_params(OpType::Face.ordinal())`,
the app seed itself, and a test compares the quick-add draft with the seed for
the whole kind table (`0..KIND_COUNT`, which is `KindInfo::ALL.len()`).

**Why.** The literal was a second copy of the seed, kept by hand. Both copies
held the same values on `origin/main` `ff5168692` (stepover 3.0, clearance
TopOfStock 25, cut TopOfStock 0, feed 1200, plunge 300, climb true,
`blend_turns` false), so no pane looked wrong yet. The drift is unavoidable:
a change in `crates/app/src/operation/seed.rs` leaves the UI's copy behind, and
then quick-add starts operations from defaults the rest of the system no longer
uses.

One test already compared the two paths, and only for one kind:
`egui_app::fresh_op_tests::a_quick_add_facing_runs_from_the_stock_top_to_the_part_top`
asserts `quick_params(Facing) == seed_params(Facing)` since #1409. That case is
narrower than it looks: `seed_facing` reads only `c.clearance`, `c.feed` and
`c.plunge`, and writes `stepdown`, `top_z` and `bottom_z` as literals, and
`OpParams::Facing` has no `climb`, `stepover`, `retract` or `tilt` field to
carry at all. On `main`, changing the deleted literal's `climb` to false, its
`stepover` to 9.0 or its `stepdown` to 12.0 left that test green. The `Face`
row is the one kind that carries every folded number, which is why the new test
pins the draft itself and walks the whole table.

**The coupling this creates, and where it is pinned.** Quick-add is
`retype_params(&OpUi::default().params, kind)` and the draft is now
`seed_params(Face)`, so quick-add retypes a value that is already a retype:
`retype_params(seed_params(Face), kind)`. That equals `seed_params(kind)` only
while `seed_params(Face)` is a fixed point of the retype law. It is one today:
`Carried::of` folds only feed, plunge, climb, clearance, stepover, stepdown,
top, bottom, retract and tilt, which is exactly the `Face` row minus
`floor_stock` (a literal 0.0 in `seed_face`) and the opt-in blends; `top_of`
has an explicit `Face => None` arm, so the Drill R-plane arm of
`retype_params` fires the same way on both paths. The new test is the pin on
that fixed point: a `Face` arm added to `top_of`, or any seed change that moves
that base under the fold, makes every quick-added op inherit different numbers
from the MCP/agent path and turns the walk red.

**Considered and dropped.** A `const` in `crates/ui` that mirrors the seed
keeps the copy and the drift. A build-time check that the two blocks of
literals match would have to parse source text. Copying the seed into `OpUi`
at startup keeps two lifetimes of the same value.

**What it costs to change later.** Nothing to undo: draft and seed are one
value. A pane that wants a different draft default for one kind gives that kind
its own seed fn in `crates/app/src/operation/kinds.rs`, which is where the
retype law and the `seed_*` rows live - `seed.rs` holds only the base literal
and the one call into them.

**Not exercised.** No window was opened by hand. The change moves the source of
a value that is identical on this base, so rendering is unchanged; the
assertions are on the params, not on pixels.

Ticket: https://github.com/NeoTech/Camcraft/issues/6887
