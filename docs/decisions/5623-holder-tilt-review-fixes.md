## #5623 - Holder tilt: the review fixes of PR #5633

**What was decided.** Three BLOCKERs of the review of the holder tilt
(reorientation clearance, the start point of a run, the rate of the
tool axis) are closed in the motion crate as follows:

1. A pose that arrives from air turns about the ball's centre, not
   about the tip, for the holder tilt only (`Swing::AboutBall` in
   `stamp_emit.rs`). Each pose of the turn, 0.25 deg apart, is judged
   by the tilt's own clearance predicate. One that touches refuses the
   path with a message that asks for an approach from clear air. The
   turn is posted as rapids at most 2 deg apart, each at the tip that
   keeps the ball centre where it is. The 5-axis stamp keeps its turn
   about the tip (`Swing::AtTip`), byte for byte.
2. A run's first station is judged at the run's start point too, in the
   pose that it starts in (`pose_run`, `fits`).
3. The complete tool axis (lean and bearing) must turn at most `RATE`
   (2 deg per mm). A run that breaks it refuses by name
   (`Refusal::Rate`). The easing of the lean alone uses `LEAN_RATE`
   (1.5 deg per mm), below `RATE`, so that a bearing that drifts on an
   eased stretch has room inside the axis rate.

**Why.** The Prime Directive: the output is correct or it is refused.
A turn about the ball's centre sweeps no new volume with the ball, and
the judged turn proves the shank, the flute and the holder clear at
each step. A refusal is the safe answer where no proof exists.

**Considered and dropped.**
- Turn the pose higher up the approach rapid: the rapid under a lean is
  not judged by this law, so it would move the problem, not close it.
- Raise the leans to absorb a bearing jump: a larger lean makes the
  turn of a bearing change larger, so it cannot close the rate class.
- Smooth the bearings by the rate: a larger change of the law than the
  review asked for; a refusal is the smaller, safe step.
- Ease the lean at the full `RATE`: then any drift of the bearing on an
  eased stretch breaks the axis rate and refuses the path.

**Cost to change later.** Low. A smarter placement of the turn (in clear
air above the approach) or a bearing smoother can replace a refusal
without a change of the file format: the tilt is not stored in the
toolpath cache, and only the posed moves change. A plan that starts its
cut with the upright tool inside the part now refuses where it used to
post a lean; a lead-in from clear air makes it post again.

## #5623 - Holder tilt: the lean is checked at the door

**What was decided.** The holder tilt's widest lean has one domain
rule, `multiaxis::holder_tilt_refusal` in `upright_tilt.rs`: absent
(off), or finite, more than 0 and at most the 85 deg escape cap. The
3D Finish arm of `OpParams::named_refusal` and of `OpParams::is_sane`
asks it, so the create command, the edit command and the project load
refuse a bad lean by name, and the generator repeats the same rule.

**Why.** Validate early (Prime Directive): a malformed parameter is
refused when the command is made, not when the operation generates
(review https://github.com/NeoTech/Camcraft/pull/5633#pullrequestreview-6276393951).

**Considered and dropped.**
- A second copy of the bounds in `sane.rs`: two copies of one rule can
  drift apart. The rule lives once, in the crate that owns the tilt.
- Clamp a bad lean into the domain on load: a silent change of the
  user's number; a named refusal is the safe answer.

**Cost to change later.** Low. A different cap changes one function.

## #5623 - Holder tilt: the port onto the twisted swarf stamp and the shaped Waterline

**What was decided.** Two changes of `main` met this branch.
- `main` (#5793) sends the ball back to the plan's centre, in air, after
  the standstill swing on a twisted region. That loop now lives in
  `stamp_emit::emit`, so the return is a word of the tip swing:
  `Swing::AtTip { recentre }`. The stamp sets it exactly where `main` did
  (a region that holds a twisted ruling). `Swing::AboutBall` has no such
  word: the ball centre holds still through its turn.
- `main` (#1531) cuts the Waterline with a flat end mill or a bull-nose,
  in an arm of its own. A stated holder tilt is refused there by name.

**Why.** Each side keeps its guarantee. The tilt turns the tool about a
ball's centre; a flat or a bull-nose edge has none, and that arm did not
read the field, so the tilt would have been dropped without a word (Prime
Directive).

**Considered and dropped.**
- Keep the emit loop of `main` in `stamp.rs` and a second loop for the
  tilt: two copies of one set of safety laws drift apart.
- Return to the plan's centre for both swings: for the tilt it adds moves
  that change nothing.
- Lean a flat tool about its corner: a different law, with its own proof.

**Cost to change later.** Low. A tilt law for a bull-nose replaces one
refusal.

## #5623 - Holder tilt: the port onto the boundary pass

**What was decided.** `main` (#5591) gave the 3D Finish a boundary pass.
The two settings work together: the tilt reads the finished path, so it
judges the boundary pass as it judges each other cut, and each cut keeps
its own feed. The two branches had both taken the tag byte `0x52` in the
stamp. The boundary pass is on `main`, so it keeps that byte, and the
tilt takes `0x54`.

**Why.** A stamp of `main` must not move. No file with a holder tilt is
released, so its byte is free to change.

**Considered and dropped.**
- Refuse the two together: there is no reason to. The tilt turns the tool
  about the ball's centre, so the pass cuts what the plan made it cut.
- Keep `0x52` for both: the lengths of the two records differ, but one tag
  for two settings makes the stamp hard to read and easy to break.

**Cost to change later.** Low before the first release with the tilt. After
it, a new byte makes each operation with a tilt stale one time.
