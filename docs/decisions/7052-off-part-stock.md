## #7052 - Stock where the model has no surface is judged, and blocks "clean"

**What was decided.** The program simulation measures the material that
stands where no model facet lies above the column (outside the part
footprint, or in an opening through the part). The reference is the
model's lowest point: a column top more than the verdict tolerance above
it is counted. The measure (`OffPart`: cells, volume, highest point and
its place, XY bounds) is kept separate from rest and gouge. The document
verdict (`ProgramSim::is_clean`) is clean only when the model surface is
met and no off-part material stands. `render_stock` reports `clean` with
this meaning, `surface_clean` for the old verdict, an `off_part` block and
a `scope` text. The setup sheet and the Deviate status line name the
off-part material with its amount and place.

**Why.** A blank with its whole outer profile uncut read `clean: true`:
the column verdict gave NaN (unjudged) to every column without a part
surface, and the aggregates did not count NaN. A false "clean" is the
most dangerous kind of wrong answer (Prime Directive).

**Considered and dropped.**
- Count off-part columns as rest in `Deviation`. Dropped: the issue asks
  for a separate report, and the rest credits (breaks, marks, corner
  reliefs) and the post's incoming-stock report read `Deviation`.
- Paint off-part columns amber. Dropped for now: the color classes come
  from `Deviation` alone; the columns keep the lilac "unjudged" paint, and
  the summary's `scope` says what is judged there.
- Measure against the stock bottom. Dropped: a bottom allowance or a grip
  for a later setup under the part is intentional stock; it is below the
  model's lowest point and is not counted.

**Not changed.** The gouge verdict, the post gate (it reads gouge, not
rest) and the color law.

**Intentional stock for a later setup.** The verdict is read after the
whole program, through all setups. Material that a later setup of the same
document removes is not counted. Material that no setup removes yet is
reported, with its place, as `off_part`; it does not block the post.

**Cost to change later.** Low: one function in `camcraft-sim`
(`stock_sim::off_part`) and three readers (MCP summary, setup sheet,
Deviate status).
