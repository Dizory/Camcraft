## #6371 - 3D Finish Parallel: show where the line spacing comes from

**Decided.** The Parallel page shows one note under the Stepover row. It
names the cusp height (no stepover stated) or the stated stepover (an
override). The note and the generator call one function,
`finishing3d::line_spacing`, so the note cannot name a source that the
path does not use.

**Why.** The page showed only "Auto" or a field. The issue asks for the source.
The code has no "finish target" type. The nearest value is the cusp height
(`tolerance`), so the note says "cusp height".

**Figure only where the generator cuts.** The note shows a figure only
when `finishing3d::spacing_accepted` (the generator's finite-positive check
and scallop ceiling, shared by `validate`; the Steep stepover is in it, because
the generator checks it for every pattern) and `finish3d_tool::ball_refusal`
(the generator's ball-nose check) both accept. Else it names the source and
no figure. It never shows a refusal reason: reasons go to the Issues card
only. The note string is cached on `State::frame_cache` by its inputs.

**Dropped.**
- A note for the other patterns. Their laws differ (no slope factor for
  Geodesic, doubled levels for Swarf). They get a note in their own slice.
- The slope factor in the figure. It needs the model. The note says
  "on flat ground and closer on slopes".

**Cost to change.** Low: one UI module and one function in motion.
