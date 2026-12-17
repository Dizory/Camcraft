## #7342 - Rotary Flow states a lean or a lateral shift, never both; a one-rotary machine leans only about its rotary

**The reporter's decision (verbatim):** "keep lead lag but only let one or the
other be selected for 4 and 5 axis."

**Decided.**
1. **One or the other, on every machine.** The Rotary Flow page disables the
   Lateral shift row while a tool lead or lag angle is set, and the lead and
   lag rows while a shift is set. Each disabled row has one line that says
   why. A project that states both (an old file, or MCP) keeps both rows open
   so either can be cleared, and generate refuses it by name:
   "Rotary Flow: lead/lag and shift both set; pick one - ...". The kernel is
   never handed both; before this, it added them, and the sum depended on the
   pass's circulation.
2. **A one-rotary machine** (the mounted machine states exactly one rotary:
   a 4-axis A or B table, or a mill-turn's C) leans the tool only about that
   rotary.
   - **Lag** tilts the tool across the feed. On Rotary Flow the passes run
     round the part, so the lag tilts the tool toward the rotary axis, and no
     turn about the rotary reaches it. It is refused at generate by name on
     such a machine, permanently.
   - **Lead** is a lean with the feed. Round the part it is a turn about the
     rotary: the same freedom as the lateral shift, held as an angle instead
     of an offset (`d = ρc·sin φ`). It is realised about the rotary
     (`tilt::command_axis_about`, the kernel's `lean_about_axis`): the tool
     turns the lead angle about the part axis, its sense from the pass's
     turn about the axis (`(n x t) . k`), clamped by the max tilt. A helical
     pass keeps the same turn; the part of the free lead that would tilt
     toward the axis is dropped, because the machine cannot make it. A pass
     that runs along the axis has no such turn, and is refused by name. PR 1
     leaves the lead as on main (a ring-band lead already posts); PR 2 turns
     it about the rotary so a helical or Spiral pass posts too.
   - Rejected: hiding lead and lag on 4-axis (the reporter keeps them), and
     storing a lead as a shift or the other way round (exact at one radius
     only; on an oval it would silently change the program).
3. **Labels.** The rows say "Tool lead angle" / "Tool lag angle", and their
   hover tips say they are tool angles, not the lead-in/out arc of #6762.
   Rotary Flow has no lead-in/out row yet (`pass_lead` is not plumbed to the
   operation), so there is nothing to rename.
4. **The pose jump.** With a lead or lag, the plunge (and an opening)
   arrives under the pass's first cut pose: the tool turns to it in the air,
   on the hop or clearance cylinder above the first station, then plunges
   under it. The retract holds the last cut pose and turns in the air on the
   next index. The first cut chord then turns only by the station step, so a
   lead of 10° or 20° generates (main refused 9° and more at move 3). With
   no lean every pose is today's, bit for bit (digests pinned from main). On
   an open pair, the Spiral link's in-cut ramp turns the lean with its own
   travel; the swept-ball guard stays the real limit there and may refuse a
   large lead (it no longer refuses at the first chord).
5. **Not done: the contact-angle range.** A read-only `asin(d/ρc)` beside the
   shift needs the band's smallest and largest centre radius, which the page
   does not hold; reading it from the model each frame breaks the frame-cost
   rule (#2238). It is left for a cached read.

**Where.** `crates/app/src/operation/rotary_flow_lean.rs` (the gate),
`crates/app/src/operation/stamp_7342.rs` (the stamp salt),
`crates/motion/src/multiaxis/rotary_flow_emit/pose.rs` and `tilt.rs` (PR 2),
`crates/ui/src/egui_app/rotary_flow_lean.rs` (the page rows).

**Pins.** `crates/app/tests/operations/rotary_flow_lean.rs`, the
`stamp_7342` unit tests (a cache saved before this change reads stale), `camcraft-motion`
`rotary_flow` suite `lean`, the `tilt` unit tests,
`camcraft-ui` `egui_app::tests::rotary_flow_lean_page`, and the unit tests of
the gate.
