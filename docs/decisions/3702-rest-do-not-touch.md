## #3702 - 2D Adaptive: rest machining and "Do not touch" together

**Decided.** The combination is refused by name at generation, before it
plans: a 2D Adaptive whose rest group is on and whose "Do not touch"
items are non-empty fails generation with
`rest_op::REST_ADAPTIVE_DO_NOT_TOUCH`
(`crates/app/src/operation/generate.rs`, Adaptive2D arm, beside the
`rest_refusal` check of #1446). This is the second option of the issue's
"Done means": "the operation refuses by name at generation, before it
plans". The refusal stands in the generator, so a document written past
the door (an old project file) is refused too.

**Why.** The rest planner `machining2d::rest_adaptive_previous` takes no
keep-out (#3346 recorded the gap at `generate.rs`): on a rest pass the
plain planner ran and the protection was dropped silently from the path,
with `verify_avoid` blocking a hit only at verify/post. The Prime
Directive prefers a visible refusal to a path that quietly drops a
protection, and "Validate early" puts the refusal at generation.

**Considered and dropped.**

- *An avoid-aware rest planner* (the first option of "Done means", the
  way the 2D Pocket composes both with `rest_pocket_avoid_with_relief`):
  new planner geometry over the rest stock, far beyond this issue's
  effort:high scope. It stays open as future work; the refusal names the
  planner's limit, so nothing is silent meanwhile.
- *A door refusal at the edits* (`SetOperationDoNotTouch` or
  `EditOperationParams`): the keep-out lives on the job, not in
  `OpParams`, so a door check would need a world read of the other side
  in two commands. The generation refusal covers every order of the two
  edits and every file written past the doors, with one check.
- *Keeping the status quo* (feature gap plus `verify_avoid`): the issue
  asks for a planner or a named refusal; a verify-time block is neither,
  and it lets a protected generate emit a path that ignores the
  protection.

**What it would cost to change later.** Replace the refusal with an
avoid-aware rest planner (the Pocket's composition) and drop the check
and the constant; the pin test in
`crates/app/tests/do_not_touch_adaptive.rs`
(`adaptive2d_rest_machining_with_do_not_touch_is_refused_by_name_at_generation`)
then asserts the composed path instead.