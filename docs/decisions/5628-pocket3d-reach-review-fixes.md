## #5628 - 3D Pocket reach judge: the review fixes of PR #5634

**What was decided.**

1. The reach judge (`upright_touch`, now in `upright_reach.rs`) sets its
   station spacing from the narrowest judged band and a depth tolerance
   `tol` (the plan's tolerance, at least 0.001 mm, at most the holder's
   1 mm clearance). Between two stations nothing can reach deeper than
   `tol` into the swept band without also reaching a station's band. A
   shank wider than the cutter is judged `tol` fat, so for it nothing is
   hidden at all. A shank that rides the plan's cut keeps the plan's
   tolerance as its slack, as before.
2. The judged band of a shank that rides the plan's cut never falls under
   half the cutter's radius. Before, a tolerance as wide as a small tool
   erased the band.
3. A path that would need more than 4e9 facet tests at that spacing is
   refused by name ("too long to judge"), so the judge cannot hang.
4. The holder tilt's range (finite, more than 0, at most 85 deg) is one
   function in the motion crate, `holder_tilt_refusal`. The operation's
   `named_refusal` and `is_sane` and the generator all use it, so create,
   edit and project load refuse a bad value.
5. The stock beside the cut stays verify's. A test pins that a holder in
   the stock gets a `ShankHit` that blocks the post.

**Why.** The Prime Directive: the judge must not report clear where a
shank or holder touches, and a parameter is refused when the command is
made. The bound on the lens depth makes the spacing a proof to the stated
tolerance, not only a sample.

**Considered and dropped.**
- An exact swept-cylinder test against each facet: a larger new geometry
  kernel; the station bound gives the same guarantee to the tolerance.
- Inflating every band by the lens depth: a shank that rides the plan's
  cut would then read every wall the ball rides as touched.
- A fixed finer spacing for all tools: no bound for small tools, and too
  slow for large ones.

**Left for the owner.** A project-format step for an active
`holder_tilt` (a conditional step that older readers refuse, as #4719
did) is a compatibility break, so it is not taken here.

**Cost to change later.** Low: the spacing and the work cap are two
constants in `upright_reach.rs`, and no file format depends on them.

## Refresh onto #5633's fixed head (takeover, 2026-12-10)

**Chosen.** #5633 now carries `multiaxis::holder_tilt_refusal` (the range
rule of the holder tilt, in the `Option` form) and its uses in
`named_refusal` and `is_sane`. This branch had added the same rule with an
`f64` argument. The merge keeps the parent's form, its call sites and its
pins, and drops this branch's copy and its second `is_sane` clause.
**Why.** One rule in one place; the words and the range are the same, and
this branch's pin `finish3d_holder_tilt` still reads them.
**Considered and dropped.** Keep this branch's `f64` form: two public
functions with one name cannot both stand, and the parent merges first.
**Cost to change later.** None: one function, same text.

## The proved-stock credit of #6224 and the path judge (takeover, 2026-12-16)

**Chosen.** `main` (#6224) and this branch changed `pocket_reach` at the
same place. Both rules stay, in this order:

1. The depth rule reads the highest material: the part, and the stock
   above it. #6224 lowers that stock only as far as the earlier
   operations are proved to have cut it.
2. Where the depth rule still fails and no stock stands above the part, a
   plain tool is judged along its path against the part (#5628).
3. Where stock still stands above the part, each tool is refused, in the
   words of #6224.

**Why.** The path judge reads the part only. Stock above the part that is
not proved away can stand over the cut, so a clear path against the part
proves nothing about it. The tests of #6224 pin that refusal, and the
tests of #5628 pin the lateral clearance. This is stricter than the
earlier head of this branch, which sent that stock to verify.
**Considered and dropped.** Judge the path also with unproved stock above
the part and leave the stock to verify: it drops the refusal of #6224.
Judge the path against the stock mesh: a new check, not a merge.
**Cost to change later.** Low: one condition in `pocket_reach`.

## Pins for the plain-tool rule and the holder margin (takeover, 2026-12-16)

**Chosen.** A review found two rules of the path judge without a test. Both
are pinned now, with no change of the code:

- A tool with a drawn body or neck keeps the depth rule. The path judge
  takes one shank and one holder cylinder. A drawn body gets to it as its
  enclosing cylinder (`tool_body::judged`), so the judge would be strict for
  a body, not loose. The rule keeps the answer of the depth rule.
- The holder is judged 1 mm fat. A tower 0.5 mm from the holder is refused,
  and a tower 1.5 mm from it generates.

The tower tests moved to `crates/app/tests/pocket3d_reach/towers.rs`. The
older file goes from 502 lines to 411; `main` has 405.
**Why.** Without the pins, a change that dropped one of the rules stayed green.
**Considered and dropped.** Judge a drawn body along the path too: a new
check, not a fix of this PR.
**Cost to change later.** None: tests only.
