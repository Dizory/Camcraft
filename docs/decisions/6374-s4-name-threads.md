## #6374 - Detect holes names modeled threads, `detect_threads` (slice S4)

**What was decided.** Detect holes (`detect_holes` with a model) names the
modeled threads of the model. Each hole that holds a thread carries
`modeled_thread` (id, label, state, cause, `replaced: false`, a note). The
answer has a `threads` list, `threads_checked` (`complete`, `not_checked`,
`not_applicable`) and a reason when the model is not checked. `detect_threads`
(MCP) scans the STEP text of a model again and lands the record as one undo
step. Nothing is replaced and no facet changes.

1. **Owner decision: option (a).** The hole stays in its group with its
   suggestion. Nothing is dropped. Recorded by the owner on the issue as
   "Owner decision (S4)". A tap or a thread mill must stay possible on every
   hole that carries a modeled thread: nothing in S4 refuses one.
2. **The match is by axis.** The thread axis is moved into the frame of the
   hole list with `setup_align::pose_in` (the pose that `material_of` uses).
   A hole holds a thread when the axis is within 0.1 mm of the hole centre and
   the extents along Z overlap. A leaning axis matches no axial hole. A thread
   with no hole on its axis is listed with an empty `holes` list and a note.
   Pins: the `thread_holes` unit tests and `the_plate_names_its_two_threads_on_the_holes_that_hold_them`.
3. **A model that is not checked never reads as "no threads".** A STEP model
   with no record, or a scan that did not finish, answers `not_checked` with
   the reason; a model with no STEP text answers `not_applicable`.
4. **`detect_threads` stands on the same facets.** It parses the STEP text at
   the facet budget of the model and lands the record only when the facets of
   that read equal the facets of the model. A repaired or changed model is
   refused by name. A STEP file with no length unit, imported with a units
   setting, is refused too (the tool has no units argument).
5. **What the hole reads as today.** On the plate the hole on each M8 thread
   axis is in the `through` group (diameter 6.7795 = the thread minor), not in
   a tapped group. S4 does not change this. The group word changes when a later
   slice (S8) lets the callout drive the hole type.

6. **Holes keep their names when `ranges_valid` is false.** The axis, the radii and
   the extent of a record stay true while other facets landed; only its facet
   ranges are void. The name is a readout and replaces nothing, so it stays,
   and the answer says `threads_ranges_valid: false`. This holds for a
   same-facet update only. After an update that really changes the facets,
   the zones can be wrong too, so the tag carries the same state and cause
   as `list_threads`: `not_replaceable`, "model changed since detection".
   One function (`ModeledThread::state_cause`) gives both. Pins:
   `holes_keep_their_thread_names_when_the_facet_ranges_are_void` and
   `a_model_update_that_changes_the_facets_gives_the_same_state_on_the_hole_tag_and_in_list_threads`
   (with the undo of the update).
7. **The check output names the modeled thread too** (owner decision, second
   paragraph). The `generate` and `verify` rows of an operation whose holes hold
   an unreplaced modeled thread get a `modeled_thread_notes` field: the hole, the
   thread and the note "this hole holds modeled thread M8x1.25, not replaced
   yet". The note states one fact about the hole. It gives no cause for any
   finding, because the same note stands on a clean row, on a row with a fixture
   hit and on a row with a real gouge. No status, count, blocking flag, held-by
   list or finding changes. The row and its notes are made together, from one
   read of the world, also in the background generate. A model with no record,
   or a record that is not current, gives one note that says threads are not
   checked and names no hole. A model that moved or turned, so that the thread is
   no longer under the stored hole, gives no note. Pins:
   `the_thread_note_changes_nothing_but_itself` (the same scene with the record
   cleared gives the same answers, notes removed; the post is still refused),
   `generate_and_verify_name_the_modeled_thread_and_change_no_verdict`,
   `a_moved_or_turned_model_names_no_thread_and_a_model_put_back_does`,
   `an_operation_of_a_second_setup_is_named_and_a_model_goes_when_its_last_reference_goes`,
   `an_operation_of_a_model_with_no_record_says_threads_not_checked_and_names_no_hole`.
   A setup that has its own alignment is read with the same pose code as the
   hole list (`setup_align::pose_in`); only the unit test with a hand-made
   rotation pins that frame.
8. **An incomplete scan is never ready.** A scan that did not run to its end
   (for example a second solid over the face budget) keeps the finds of the
   solids that were read. Each of those rows is `not_replaceable` with the cause
   "threads not checked: ...", and `replaceable` is false, in `list_threads`,
   `detect_threads` and every other readout. The hole tags and the operation
   notes say "threads not checked" and name no hole. One function,
   `ModeledThread::state_cause`, gives the state and the cause for all of them.
   Pin: `an_incomplete_scan_shows_no_ready_or_replaceable_row_anywhere`.

**Why.** The tap-drill pairing and the gouge check both read the modeled
thread as a hole today and nothing names it. A name on the hole row lets a
reader see why, before the replace slices change the geometry.

**Dropped.** Option (b), taking the thread position out of the hole groups
(it would remove the drill and tap suggestion before a replace exists), and
option (c), a hole marked "unverified" and kept out of `create`.

**Cost to change.** The answer fields are additive. The command is one small
file; the match is one file.

**Not exercised here.** A setup with an alignment that moves the part (the
unit tests pin a hand-made rotation of the pose, not a setup alignment). A
mesh-only model has no thread record.
