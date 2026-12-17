## #7409 - A radial stock to leave on Rotary Parallel, Rotary Flow and Rotary Guided

**Decided.** The three rotary ball kinds take a `stock_to_leave` (mm, 0 by
default). Each kind plans its whole program with a ball of radius
`r + stock_to_leave` and then moves each emitted tip back along its own
pose by the allowance (`motion::multiaxis::rotary_leave`). Verify's
envelope law (f) judges such a program against the part grown by the
allowance (`sim::stock_sim::scan_leave`, `VerifyContext::ball_leave`).

- **One law, three kinds, one place.** A ball of radius `r` whose centre
  stands on the part offset by `s` is a ball of radius `r + s` on the bare
  part. So the centre drop, the pass, pair, spiral and ramp builders, the
  steep-end, thin-end and equator stops, the band guard and every
  swept-ball guard (`prove_path`, the lead and link proofs, the pass chord
  guard) read the grown ball and keep it `s` off the part, as the issue
  asks. Only the tip changes: `tip = centre - r·pose` for the real ball is
  `tip_grown + s·pose`. The centres, the poses and every proof stay as
  planned.
- **The guard proves the emitted path.** The kernel's guards prove the
  segment between the planned centres with a demand of `r + s - TOUCH`
  plus `axis_drift(r + s)`. The laid-down path has the same centres at
  each end, and its real centre swings `axis_drift(r)` off that chord
  between them, which is less. So the proof covers the emitted path, with
  a margin.
- **Arcs.** An arc moves whole only when both ends move by the same
  vector (its pose does not turn); the in-plane part of the shift moves
  the centre word. Any other arc, and a move that does not start where
  the one before it ends, are refused by name. No case of either was
  seen on the fixtures; the refusal is the fail-closed answer.
- **The real ball's scallop.** The cusp is cut by the real ball, so the
  Auto stepover keeps the real ball's scallop law: Flow and Guided state
  `scallop_stepover(r, tol)` to the grown run. Rotary Parallel's raster
  law reads `tool_diameter`, so with no stated stepover its budget is
  scaled by `r / (r + s)`. That gives the real ball's spacing, and the
  chord budget only gets finer.
- **0 is bit for bit.** `s == 0` calls the kind unchanged. The project
  file writes the key only when it is not 0 (the `lateral_shift` law),
  and the staleness digest adds bytes only when it is not 0. So every old
  project opens, saves and stamps as before.
- **Negative is refused.** A negative or non-finite value is refused at
  the command and the loader (the sane door, named by
  `field_refusal`'s `stock_to_leave must be 0 or more`), and again in the
  kernel (`check_leave`). The issue lists a negative allowance smaller
  than the ball as a later step. That needs its own proof of the end
  stops for a ball smaller than the tool.
- **Verify.** Law (f) for `Mode::Rotary` with `ball_leave > 0` rolls the
  grown ball on the bare mesh. Its centres are the tips lifted by the
  REAL `r` along each pose. A ball in the allowance then reads as a gouge
  of the op. The allowance itself is not rest. `ball_leave` is a field of
  its own, not `stock_to_leave`. Rotary Offset already feeds its shelf to
  `stock_to_leave`, and its verdicts stay as they were.
- **The leave table.** `stock_to_leave_of` now gives the allowance of the
  three kinds. So the next operation's rest and stock-at-start readings,
  the avoid clearance and the kept-part law read it, as they read every
  other kind's leave.
- **The radial field law is unchanged.** `rotary_hits` carves the stock
  with the real cutter at the emitted tips and convicts only the bands
  above the flute for a cut. The material that the allowance leaves is
  real material that a shank can strike. Reading it as part would hide a
  real collision.
- **Rotary Parallel's links.** Its clearance and retract are tip radii
  (the relink places the grown centre `r + s` above them). With the
  allowance, the link tips stand `s` further out. That is safe, and the
  guide says so. A stated radial band is trimmed on the grown tip, so
  the real tips land in the band moved `s` outward: a pass can run up
  to `s` past the stated outer band edge. No band check runs after the
  tips move. This is safe, because the move is outward and the ball
  stands `s` off the part, and it is named: the op's note states the
  allowance, and the guide says that the passes stand `s` further out.

**Dropped.**
- A split of `r` into a placement radius and a tip radius at each of
  about thirty kernel sites (pass, spiral, ramp, emitter, helix, guards,
  links, posing). That is more code in files that seven open rotary PRs
  also change. The grown-ball run plus one tip pass is the same geometry.
- A shift of `Finish3DParams::tool_diameter` outside the kernel call.
  The plunge guard (`guard_posed`) reads the same params, and it must
  keep the real tool.
- Judging rest on the bare part with the allowance subtracted. The
  grown-ball scan is exact for a ball, and it also convicts a ball that
  enters the allowance.

**Cost to change later.** A negative allowance needs a proof of the end
stops and the guards for a ball smaller than the tool, plus a door change.
A per-kind kernel split can replace `rotary_leave` with no change to the
file, MCP or UI.
