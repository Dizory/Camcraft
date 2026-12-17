## #7479 - Rotary Offset: level entry read at the level's radius, and a lead-out arc at the level end (slice B)

Slice A of #7479 (Rotary Parallel and Rotary Contour tangential leads) is
a separate PR. This file is slice B only: Rotary Offset.

### What was found first

The entry option is not missing. Rotary Offset already carries the 3D
Pocket's entry family. `OpParams::RotaryOffset` has `entry` (Plunge,
Ramp, Helix, Arc), `helix_radius` and `links.approach` (ramp angle,
helix angle and pitch, arc radius). The Lead in / Lead out tab shows them
(`lead_page::leads_tab`, tag `ro`). The project file writes them, and the
MCP `add_operation` / `edit_operation` params patch reads them through
the same DTO. The wrap ladder (`machining3d::pocket3d_air_split`) runs
each arm in wrap space under the 3D Pocket's own descent law
(`machining3d::descent`). A probe on the stepped bar under a 4 mm stock
bar, for Zigzag, Offset rings, Waterline and Adaptive, gave:

- Plunge: one straight radial dive into new stock at each level start.
- Ramp, Helix: no straight dive into new stock at any level start.
- Arc: a dive where the arc's lead room is blocked, named.

So this PR does not add a second entry law. It keeps the pocket's and
fixes what is wrong or missing about it on the wrap:

1. **The angles are read at the stock's radius, not at the level's.**
   The developed sheet measures `s` as arc length on `rho_ref`, the
   stock's outer radius. At a level whose ball centre stands on radius
   `rho + r`, one developed millimetre along `s` is `k = (rho + r) /
   rho_ref` true millimetres. A ramp stated at 3 degrees then descends
   at up to `atan(tan 3 / k)` in the world: steeper than stated, which is
   the unsafe side.
2. **The fallback notes do not name the level.** They name developed
   `(s, v)` coordinates once per path (`note_once`), so the levels that
   fell back are not readable.
3. **There is no lead-out at the level end.** Every level ends in a
   straight radial lift.
4. **No pin** says that a level start with Ramp or Helix does not plunge
   into stock, and the guide still says "Entry: Plunge, down the radial".

### What was decided

- **Level-radius law (`machining3d::developed_entry`).** On the wrap
  only (the ladder is handed the wrap's `seam`, whose period is
  `2 pi rho_ref`), and only when an entry other than Plunge is asked,
  each level's params are mapped before its descent:
  - The ramp angle (the entry's and the transition's): `tan a' = k tan a`,
    with `k = min(1, (z + r) / rho_ref)` at the level's own plane `z`
    (the lowest centre radius the ramp reaches). A run along `s` is `k`
    times its developed length, and a run along the axis is not shrunk.
    So the true slope is never steeper than stated. `k` is capped at 1,
    so an air level outside `rho_ref` never steepens an axial run.
  - A Ramp with no stated angle (the entry's ramp angle `0`, one
    straight chord) zig-zags at the ladder's ramp angle (the Level to
    level ramp angle, 3 degrees by default) on the wrap. A chord from the
    last level's end can be nearly vertical, and that is a plunge in all
    but name.
  - The helix angle, when stated: `tan a' = tan a (1 + k) / 2`. A
    developed circle of radius `h` is a world ellipse with semi-axes `h`
    (axial) and `h k` (around). Its perimeter is at least `pi h (1 + k)`,
    so the true helix angle is never steeper than stated. A stated
    pitch, and the default law (one helix diameter of drop per turn),
    are drops per turn, not angles, and keep their value.
  - The developed geometry is still proved by the pocket's own laws (the
    superset law: the run lies in this level's cutter-centre area, which
    every level above has cleared; the ramp, arc and helix do not cross
    an earlier cut). Nothing is loosened.
- **Level-named notes.** On the wrap with an entry asked, each note that
  a level's descent states is prefixed `level R <radius>:`. Because the
  prefixed text no longer matches, a later level that falls back for the
  same reason says so again, with its own radius. A small
  `PathBuilder::tag_notes_since` (a child module of `cl::path`) does the
  prefixing.
- **Lead-out arc (`machining3d::level_exit`), new Approach flag
  `level_exit_arc`.** Off by default (today's straight lift). On, after a
  level's last pass, a quarter arc rises tangent to the last cut, in the
  vertical plane of that cut. It is planned as the mirror of the arc
  entry (`entry_arc::arc_lead_swept` toward the reversed direction, fan
  reversed), so it is proved by the arc entry's own law: its whole run
  lies in this level's cutter-centre area (`chord_clears`). That area is
  clear of the model at every height above the level, and the level's
  passes have cut the stock over it. The radius is the arc radius (the
  tool diameter when unset), halved up to twice. The arc's top stays at
  or under the clearance plane and the retract plane. It is not run on
  a Keep down level link (the next level then feeds on from the end, and
  a rise would only be fed back down), on a lifted shell (no proof), or
  when the last move is not a cut on the level's plane. An arc that does
  not fit leaves the straight lift, and the note names the level and the
  reason.
- **World swept-ball proof (`multiaxis::rotary_offset_entry`).** With an
  entry or the lead-out on, every non-rapid move of the posed program
  whose radius about the axis changes (each descent, each lead-out, each
  stand-in dive) is proved by the Rotary Flow guard's exact segment
  distance (`rotary_flow_guard::seg_clearance`). It keeps the ball centre
  at least one ball radius off every model facet, with the guard's
  allowance (`TOUCH`) and its axis-drift bound added. The move is read on
  sub-chords. Each sub-chord is exact at its joints (the tip on the line,
  and the pose is the controller's blend there, `pose_at`), and each
  carries at most 1e-8 mm of drift. Read over a whole chord, the
  drift bound is direction-blind: on the stepped shaft it refused a
  ramp whose ball stood 1.0000026 mm from the end face that the ladder
  erodes to, while the pose turned only about the axis. Read finer, the
  same law holds that ramp, and it still refuses a ball inside its
  radius (unit pin). Each such move also stays at or under the
  clearance radius. If any move fails, the whole ladder runs again with
  Plunge and the straight lift, today's program, and a note names the
  level radius, the move and the reason. The proof is against the model
  because the stock is what an entry cuts. The stock of the level is
  covered by the superset law above, and the application's
  `plunge_solid::audit_bar` still judges the final posed program against
  the bar.
- **Off is bit-identical.** Off is Entry Plunge, no Level to level entry
  other than Plunge, and Level end Lift, which is every saved Rotary
  Offset. Then the mapping, the note prefix, the world proof and the
  lead-out are all skipped, and no number is multiplied by 1.0. Pinned:
  the goldens and `examples/catalog/multiaxis/wrapped` are unchanged, and
  a test compares the program with the option off against today's.
- **Surfaces.** The Lead in / Lead out tab of Rotary Offset gains a
  "Level end" row (Straight lift, Arc) and a line that says the angles
  are read at each level's radius. The project file writes
  `links.approach.level_exit_arc` only when it is on, so old projects
  resave byte for byte. MCP `add_operation` / `edit_operation` set it
  through the same params patch. The guide's Rotary Offset table names
  the entry types, the level end and the fallback. The door refuses
  `level_exit_arc` on every other kind by name, because no other ladder
  reads it.

### Seam, Adaptive and continuous A

- **Seam.** The developed cover is two laps long. A helix or ramp near
  the middle of the cover crosses the seam inside the copy and maps to
  one continuous world motion. Near a cover end, the level's
  cutter-centre area stops at the cover's rectangle, so a helix or
  lead-out that would run off it is not proved and falls back, named.
- **Adaptive.** The HSM planner's own seam refusal (`hsm::Seam`) is
  untouched. Its levels keep their own entry (the bore it spirals out
  of), and its fallbacks to Offset rings keep their own notes. The
  level-radius mapping reads the same params, so an Adaptive level's
  helix is held to the stated angle at its radius as well.
- **Continuous A (two laps for each level).** A level's passes cover the
  two-lap cover, and the entry is made once for each level, at its first
  pass. The lead-out is made once, after its last pass. Neither adds a
  lap. The spindle-C stamp (`rotary_gate::stamp_spindle_c`) reads the
  posed program as before.

### Dropped

- **A second, rotary-only entry law** (ramp or helix built on the posed
  path). The pocket's law already proves each arm in wrap space and
  names every substitution. A second law would duplicate it and drift
  from it.
- **Per-level helix radius scaling** (a world circle at each level).
  A world circle is an ellipse in the developed sheet, and the pocket's
  helix law and its disc proof are circles. The world ellipse is
  narrower than the proved developed disc, never wider.
- **Proving every move of the program in the world.** The cut moves are
  the ladder's, unchanged by this option. Proving them here would refuse
  programs that ship today for reasons outside this issue.

### Cost to change later

The level-radius law is one function of the level's params
(`developed_entry::level_params`). A finer law (per-direction ramp
scaling) replaces it alone. The lead-out is one call at the end of a
level in the shared ladder, so the 3D Pocket could open it by lifting
the door's refusal, with its own pins.
