## #3756 - Bore rides the shared circle ring set; its ring restarts link at depth (2026-12-18)

- **Chosen:** `bore`'s Rings strategy takes its rings from the shared
  circle ring code (#3755): `ring_loop` polygons sized by the operation's
  own `tolerance` sagitta budget, cut as the polygon's exact half-turn
  arcs (`ring_walk`, G3 climb / G2), and linked ring-to-ring at depth by
  the ring law (`RingLinks` with a `CircularDisk`: center, `rc`, climb,
  `stepover = rc / count`, `rings = count`, `inside_out = pass_start !=
  Outside`). The certification disk is the shared 512-tessellation
  `circular::disk`. The per-hole `Motion` is built inside the hole loop,
  so no hole reads another's top of cut and each hole carries its own
  ring links. The #3360 entry sweep (dive at the hole centre, radial
  sweep opening the innermost ring) stays as pass 0; ring phases
  alternate on the ring index. The Helix descent guard in
  `descent_helix::plan_helix` keeps the circular tangent law off a pass
  start at the disc centre, where it has no tangent by definition, and
  lets the general room law place the orbit.
- **Why:** the issue's contract: Bore has no own ring code, rings are
  exact arcs by the chord tolerance (not a fixed 256 chords), and the
  ring-to-ring link is a stepover link at depth - a lift only with a
  named reason. The old ring restart lifted to hop and plunged back down
  the column just cut (#1665's named lift), the P1 defect. The sweep is
  not ring code and not a ring-to-ring link: it is the #3360/#1556 entry
  cut, and the floor-coverage law needs it - with rings only, a
  one-ring hole dives at a floor-room point off the wall (M8.1's dive
  rule) and leaves the inner floor disc uncut (bore_core_tests'
  `worst_uncut_within` measured a 0.83 mm gap on the (10, 20) fixture).
- **Considered and dropped:** dropping the sweep and covering the inner
  floor another way - dropped because the coverage argument (#1556: the
  dive's disc and the ring's band meet or overlap whatever the ratio)
  is proved with the sweep, and re-proving it without one had no route.
  Letting the circular tangent helix law run at the centre - dropped: it
  answers `rho > 1e-12` and falls back to a ramp along the sweep, losing
  the helix the baseline posts (28 arcs became 0 in the full-turn pin).
  `CircularDisk.rings = passes.len()` - dropped: the sweep is not a
  ring, and `plan_helix` reads `rings` as the ring count.
- **Test-shape updates, each with its baseline evidence:**
  `full_turn_halves`' bore count 49 -> 42 (the 256-gon fitted to three
  arcs per ring; the shared set writes two exact half turns - the helix
  entry's 28 arcs are unchanged); `bore_ramp_angle`'s ring-restart test
  rewritten - the axial dive and the "column" note it pinned are exactly
  what this issue removes, and the #1665 naming law stays pinned by the
  first test (ramp angle never exceeded). The catalog golden
  `2d/hole-work` regenerated: every level loses its lift-and-replunge
  block and its three fitted arcs become two exact half turns; the dives,
  sweeps and level links are byte-identical.
- **Old-planner records updated at the quick gate's first run** (both are
  pins of the OLD planner's readings; the pin helpers print the table as
  read, ready to re-pin): the `kernel_laws` bore readings table
  (`lifts 1->0, re 1->0, col 1->0`; the unnamed link lift that broke the
  link law is gone, "link L6" -> "L6" - the standing L6 is the law's own
  reading of a full-width cut outside a named slot, which Bore reads on
  every kind); and the nine `kernel_bore_*.cl` goldens regenerated with
  the sanctioned `WRITE_GOLDEN=1` route (auto 62 -> 26 moves, through 93
  -> 39; the per-ring rapid-up/plunge-down blocks are gone, the rings are
  the exact half turns, the links are tangent arcs at depth; no other kind
  moved, no note changed - the baseline lift was unnamed).
- **App-side records re-pinned at the quick gate's rerun** (both pinned
  the OLD planner's shape; found by the rerun's two red app suites):
  `hole_order_bore.cl` regenerated with the sanctioned `WRITE_GOLDEN=1`
  route (328 -> 128 moves; the per-ring rapid-up/plunge-down blocks are
  gone; the hole order the test exists for - start pick first, end pick
  last - is unchanged, and its own `cut_order` assertion passed before
  and after); and `bore_entry.rs`'s NC shape assertion re-pinned from
  `plunges > 0` ("the ring re-entries are plunges into cut columns") to
  `plunges == 0`: the rings now link at depth and every descent of a
  non-centre-cutting cutter is the named ramp substitution, so no Plunge
  move stands. The safety properties are untouched: the audit's
  `first_solid_plunge == None` stays, the named substitution stays (it is
  now the witness that the law fired), and the centre-cutting test in the
  same file still convicts a real axial dive, so the audit is not blind.
- **Cost to change later:** removing the sweep re-opens the one-ring
  floor gap (`bore_core_tests` refuses it); removing the centre guard
  turns a helix-entry bore's helix into a ramp (`full_turn_halves`
  counts the arcs); changing `rings` mis-sizes the helix room law
  (`plan_helix`'s concentric fallback).