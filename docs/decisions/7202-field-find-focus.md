## #7202 - A field search request stays until its field holds the focus

**What was decided.** The find-a-field request (`layout/field_find.rs`) is
no longer used up in the first frame that draws its row. It stays open
while the row asks for the focus, and ends in one of two ways:

- `Focused`: the control that claimed the focus (`field_ring::claim_focus`
  reports its id) still has the focus two frames after the claim. egui keeps
  a newly given focus for the frame it was given even when the widget is not
  drawn, so only the frame after that proves the focus held.
- `Expired`: 30 frames (`FRAME_LIMIT`, about half a second at 60 Hz) passed
  without that. The operation page then writes the status line
  `Field search: <field> did not take the focus`, and a `tracing` warning
  names the field.

The row scrolls into view on each frame that it still asks for the focus.
The break-through test goes back to the standard 1366x768 window, and a new
pin runs the Drill case at 1280x720 and 1366x768.

**Why.** At 768 pt and lower the Break-through row of a Drill starts out of
view. The old request was taken in the first frame, the focus request did
not hold, and nothing asked again, so Enter did nothing (reproduced on
`main` 92c25cea9). A bounded wait keeps the one-slot design (nothing grows)
and gives a visible end, as the issue asks.

**Considered and dropped.**
- A longer fixed freshness window without a focus check: it would still
  lose the focus when the scroll takes more frames, and it ends silently.
- Wall-clock time in place of frames: the tests run frames, and egui's own
  scroll and focus rules are per frame.
- Setting the status for a `Focused` end too: a focused field is its own
  feedback; only the failure needs words.

**Cost to change later.** Small: `FRAME_LIMIT` and `HOLD_FRAMES` are two
constants in one file; the status text is one line in `op_page.rs`.
