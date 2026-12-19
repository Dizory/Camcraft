# 7729 - the probe log import and its decisions

## #7729 - ImportProbeResults, the FN 16 parser and the MCP tool

**What was decided.** The choices this branch made without an order, with
what each would cost to change.

**1. The parser lives in `crates/post` and the grammar is self-specced.**
`crates/post/src/post/probe_log.rs` parses lines of `OP <cycle> K
<measure> X <x> Y <y> Z <z>` (keys in any order, any case, all required).
No control publishes a machine-readable FN 16 printout format, so the
grammar is our own, documented in the module, written from Heidenhain's
published documentation of the F-PRINT log (behaviour only). A line whose
first token starts with `;` is a comment (the F-PRINT header convention)
and is skipped; a log of only comments refuses as "no measurement lines".
It shares
`ProbeSample` with the #485/#7728 work so a writer and this reader stay
aligned. Cost to change: one module plus its tests; the join code reads
`ProbeSample`, never the text.

**2. The component lives in `operation/probe_results.rs`, not in
`schema.rs`.** `schema.rs` is 1203 lines, past the 400-line law. The
`failure` module is the precedent: a component whose reader sits beside
its computation (`operation/failure.rs` re-exports a schema component;
here the component itself lives in the operation module). Cost to change:
one `pub use` line and the file's location.

**3. The join is strict: every K joins, and every measuring touch is
measured.** A logged K the operation does not have refuses by name; a
measuring touch the log does not state refuses by name; a touch the path
does not state sane refuses. A partial log stores nothing. Dropping the
strictness was considered and refused: a deviation table missing one K
reads as a full measurement to the operator, and a silent wrong answer is
the worst failure (Prime Directive). Cost to change: the two set checks
in `join_probe_results`.

**4. The logged numbers are work coordinates, and the mapping is
scale, sign-undo, datum placement.** The control reports trips relative
to its active datum. The import scales the log to mm (an inch log says
so), signs back the axes the machine states inverted (#392), then maps
`p_model = pos + R * w` with the WCS entity's placement - the same frame
the post's WCS context reads (`posting.rs wcs_context`). A tilted WCS
(`offset_frame` `Rotated`/`NonFinite`) refuses by name; a flipped WCS
refuses because probing through one is refused at the verification gate
(#1720), so its log cannot be mapped. Cost to change: `map_sample` and
the two match arms in the command.

**5. The deviation is `(measured centre - nominal trip) . n_out - r`.**
The measured ball centre is `model + r_eff * n_out` with
`r_eff = probe tool diameter / 2`; the radius cancels in the dot product,
so the stored number is the surface offset alone. Positive means the
measured surface stands outward of the nominal trip: more material than
the model states. The nominal trip is `moves[touch.index].to` and the
outward normal is the negated travel direction of that touch
(`cl/touch.rs`). Cost to change: the formula in `join_probe_results` and
its pins.

**6. `units` is an optional argument; the default is the document's
unit.** The MCP tool states `"mm"` or `"inch"`; with no argument it reads
`units::of(world)`, so a document set to inch reads an inch log without
an argument. Every stored number stays mm (the internal law); the record
and the project file keep the unit word so a reload reads the raw
numbers back as they were logged. Cost to change: the handler's match.

**7. The project file writes an optional key: no version bump.**
`probe_results` is an `Option` key of `OperationDto` with
`#[serde(default, skip_serializing_if = "Option::is_none")]`, the `area`
and `failure` precedent: older files load, and a file without the record
keeps its bytes. Cost to change: the DTO and its two wiring lines.

**8. Refusals read as-is (`CommandError::Needs`); a file that cannot be
read is `Invalid`.** A parse, join or frame refusal names the file and
the reason exactly as the user must read it; `Needs` displays without a
prefix. Cost to change: the two `map_err` calls in the command.

**9. The MCP tool takes `file`, and gets its own FilePathAccess row.**
`import_probe_results` reads the log path argument `file` (not `path`),
so `live.rs` carries one gate row for it. The local prompt generates its
own line from the tool table (no edit); the site guide gains one row;
`docs/agents/mcp-tools.md` regenerates with the reference command; the
drift suite's Gate map names the new module. Cost to change: the four
doc-side touches if the name changes.

**10. `DeleteOperation` snapshots the results like the failure record.**
The data leaves with the operation on delete and comes back on undo, the
`failure` precedent one line each in `create.rs`. Cost to change: the
three lines in `DeleteOperation`.

**Why.** Issue #7729 asks for an undoable `ImportProbeResults` command
and an `import_probe_results` MCP tool: a control that runs a probe cycle
prints its trips (FN 16 F-PRINT); the document must turn them into model
points and normal deviations, store them on the operation, and undo the
import exactly.

**What was considered and dropped.** Storing per-K results on the tool
rather than the operation (dropped: the measurement belongs to the cycle
of one operation). Guessing the unit from the numbers (dropped: an inch
log of small trips is indistinguishable from a mm log; the unit is
stated or taken from the document). Mapping through a tilted WCS (dropped:
the post refuses probing through one, so the import refuses too). A lenient
join that stores the K's it has (dropped: see 3).