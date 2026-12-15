## #7072 - a path note that reports lost coverage marks the path incomplete

**Decided.** A path note has a kind, set by the generator when it writes
the note: `NoteKind::Info` (the default, `PathBuilder::note`) or
`NoteKind::LostCoverage` (`PathBuilder::note_lost` / `note_as`). A
lost-coverage note goes into `notes` as before and also into the new
list `Toolpath::lost`. No reader reads the note text to find the kind.
A current path with a lost note reads `incomplete` (the state of #5942):
- MCP and scripts (`generate`, `get_job`, `verify`): `status:
  "incomplete"` and a `lost_coverage` key with the notes
  (`op_view::mark_incomplete`, `operation::lost_of`);
- UI: `Word::Incomplete`, so the Browser shows "incomplete", the
  operation band and the chip show "Incomplete", and the Issues card
  has one row "<op>: Incomplete: <note>. See the path notes.";
- the project file saves the list as the additive key `lost` of the
  path cache (absent is none).

Lost-coverage notes in this PR (3D Finish, `crates/motion/src/finishing3d`):
every note that says material "stands as rest, reported not cut" (rings
refused ring entries; raster, flow, shadow, drape, morph, polar, pencil
and geodesic refused samples or runs; polar bands without a facet
plane; geodesic vertices that the boundary cannot reach), the steep
flanks "left uncut" with waterlines off, the drape boundary runs "not
draped", and the geodesic run count cap ("the rest of the field was not
marched"). Every other note stays information, for example the entry
substitutions of 3D Pocket (a helix, a ramp or a plunge in place of the
refused entry, which still cuts everything) and the 3D Finish ramps of a
non-centre-cutting tool.

The list rides each copy and join of a path that already carries
`skipped`: the builder, `cl` transforms (rigid, tilt frame, rotary,
copies), `machining3d::feed`, `stitch`, the boundary clip and the WCS yaw.

The Checks card now also judges an `Incomplete` operation for collision
and fixture rows. Before, an incomplete path was left out, and a 3D
Finish path that now reads incomplete must not drop out of the collision
judgement.

**Not changed.** The post hold. `verify` still lets an incomplete
operation pass its gate, as for #5942. Whether a lost-coverage note
holds the post is the maintainer's decision (ASK on #7072). Generator
moves are byte identical; only the status changes. No
`GENERATOR_OUTPUT_VERSION` bump: the moves do not change.

**Why.** The Prime Directive says that a path that is computed only in
part is marked incomplete, not reported as done. The kind is data at
the place that knows it (the generator), so a reworded note cannot lose
its kind, and an information note cannot become a false alarm.

**Dropped.**
- Matching the note text (as `approach_page::entry_status_lines` does for
  entry notes): a text change would silently drop the mark.
- A typed note (`Vec<Note>` in place of `Vec<String>`): about 400 call
  sites and many tests compare note strings; the side list gives the same
  data with a small diff.
- Setting `needs_review`: that list is set by migrations and cleared by
  the user; a generator fact belongs to the path, like `skipped`.

**Known limits.**
- A path cache saved before this change has no `lost` key, so it reads
  as before (`ok`) until it is generated again.
- Paths rebuilt by the multi-axis, wire, plasma and waterjet generators
  copy only `notes` from a base path. None of them takes a lost note
  today; a later lost note there must also carry `lost`.
- The 3D Pocket notes that skip a level or a rest pass ("Do not touch")
  and the shaped waterline loop-count note can also leave material. They
  stay information in this PR; they can move to `LostCoverage` with their
  own pins.

**Cost to change later.** Low: a note moves between kinds by its call
(`note` or `note_lost`); the readers do not change.
