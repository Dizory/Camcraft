## #7573 - Rotary Flow stepdown: plan the pattern once and hold it per level

**Decided.** A Rotary Flow stepdown (#7470) plans each band's flow pattern
once for the whole ladder and hands that one pattern to every level. The
program does not change: it is the per-level plan, move for move and note
for note.

- **What the pattern is.** A band's pattern is its flow passes, each pushed
  out until the ball clears the mesh (`flow_pass`), and the cut sense each
  pass is walked in (`orient_band`). On a 13-level oval this is about 97 %
  of one level's time. Everything after it (the hold, the air split, the
  links, the leads, each level's proof) is cheap and still runs per level.
- **Why sharing is exact.** The ladder calls the kernel (`flow_core`) once
  to size the ladder, then once per level. Every call gets the same chains,
  mesh, axis, stock, control and params: the ball grown by the stock to
  leave, the stepover, and the clearance and retract both set to the
  ladder's hop, which is computed once before the first call. The calls
  differ only in their `AirSpec`: the floor, the level above's floor and the
  air count. The pattern never reads the `AirSpec`. The hold
  (`Air::hold`) and the span split (`Air::spans`) run on the pattern
  afterwards, in `rotary_flow_family`. So each level's pattern is the same
  value, and handing on the first one is the same as planning it again.
- **The memo** (`rotary_flow_plan::PatternMemo`) belongs to one
  `rotary_flow_levels` call. Only that call's levels see it. It keys each
  pattern on:
  - the whole planning frame, `Basis`, compared by value (`Basis` now
    derives `Clone` and `PartialEq`, every field compared);
  - the band index, the pass range, the pass count, the ball radius and the
    chord budget (bit for bit), and the climb flag.

  A key that misses plans afresh. A refused plan is not kept, so its
  refusal comes from the first call, as before.
- **Outside a stepdown nothing changes.** `rotary_flow_over` and
  `rotary_flow_held_level` pass no memo. The planning is the same code,
  moved into `rotary_flow_plan::plan`.
- **Timing pin: a count, not a clock.** `Levels::plans` counts the patterns
  the ladder planned. The pin says 1 on every stepdown fixture (oval 5
  levels, groove 5, hex bar 3). The per-level ladder planned `n + 1`
  times. A wall-clock bound would flake on a loaded gate host. The count
  is exact, and the pattern is where the time went. The PR body has the
  timings re-measured.
- **Identity pin.** The joined program's digest (FNV-1a over the exact
  `Debug` text of every move and note), with its move and note counts, on
  the oval, the groove and a new hex bar fixture. The digests were taken on
  `main` at 96193c3b21, before the change (`stepdown_once.rs`). The 13-level
  timing oval gave the same digest before and after at both tolerances.
- **No new refusal, warning or note.**

**How this meets #7380 (the flat-face pose law, open).** In #7380 the
frame depends on the level. `flow_core` sets `basis.flats` (the flat law)
only where the level has no floor. So the roughing levels plan without the
law and the finishing level plans with it, and their patterns differ. The
memo is keyed on the whole `Basis` by value, and #7380 adds `flats` to
`Basis` (`FlatLaw` derives `PartialEq`). So after the merge:
- the roughing levels share one "law off" pattern, and the finishing level
  and the sizing plan share one "law on" pattern: two patterns for each
  band, never one handed across the law;
- if a later field of `Basis` cannot be compared, the derive stops the
  build. It never compares less than the whole frame.

The merge has no textual overlap with #7380's hunks: #7380 changes the
`basis` lines of `flow_core`, and this change changes the pass loop and the
signature. On #7380's side, a fixture with flats gets `plans == 2`, and the
hex bar's finishing level takes the flat law. So whichever PR merges second
re-takes the hex bar digest and its plan count from the `main` it merges,
with the reason in that PR. #7385 (lean) and #7538 (Flow leads) touch only
emission (`Emitter`, `Leads`), which still runs per level. The family file
is not changed.

**Dropped.**
- Planning the finishing pattern once and deriving each level's air test
  from its own copy before the levels run (planning and emission as two
  phases in `flow_core`). This moves more code and changes which refusal
  comes first when two bands would both refuse. The memo keeps the
  kernel's control flow as it is.
- Skipping each level's proof (`prove_path`). A held level's moves are not
  the finishing plan's moves, so each still needs its own proof. It costs
  about 2 % of a level.
- A wall-clock pin (above).

**Cost to change later.** A new input of the pattern that can differ
between the levels of one ladder must join the key: a new field of
`Basis` joins it by itself. Making the stepdown work for Guided and
Parallel (#7471, #7472) is the same move on their own pass planners.
