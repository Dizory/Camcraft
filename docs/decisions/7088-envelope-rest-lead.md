## #7088 - A finish envelope with only rest over its gate leads with the rest

**Decided.** `Warning::Envelope` gets an optional field `over:
Option<EnvelopeOver>`, with `Gouge` or `Rest { x, y }`. The mill envelope
law (`sim/src/verify/finish.rs`) sets it from its own gate decision: `Gouge`
when the gouge is over its gate (with or without rest), `Rest { x, y }` when
only the rest is over its gate. For `Rest`, the text is "finish envelope:
<rest> mm rest left at X<x> Y<y> (gouge <gouge> mm, inside tolerance)": it
leads with the rest and names the rest point, not a move. For `Gouge` and for
`None`, the text is unchanged ("finish envelope near move N: <gouge> mm
gouge, <rest> mm rest"). The field `at` is unchanged: the cutting move
nearest the deviation's XY, which the move highlight and the MCP finding
still use.

**Why.** On rest that hides under an overhang, the move nearest in XY runs
on the face above it (17 mm above in the trial of #7036). The old text read
as "a small gouge at move N", and the user looked for a gouge that is not
there. The rest point is the region that is responsible for the rest; no
cutting move is.

With the gouge inside its gate the rest is the larger reading (the gouge
gate is at most the tolerance, the rest gate at least it), so the scan's
worst point is the rest point. No change to the scan was needed.

**Dropped.**
- A new warning variant for rest only: each test and each consumer that
  reads `Envelope { rest_mm, .. }` would miss it, and the variant name is a
  file contract.
- Store the gate values in the warning and decide in the text: the text has
  no tolerance in scope, and the gate is the law's decision, not the text's.
- Set `over` in the other Envelope producers (posed contact, shaped rest,
  turning revolve, drilling floor): they already report at the move that is
  responsible, and the issue is about the mill scan. They keep `None` and
  the old text.
- Move `at` to a different move for rest: no move is responsible for rest
  that the tool did not reach. The highlight keeps the nearest move.
- Fix the hidden-rest scan that can move the worst point to the hidden rest
  when a larger gouge exists (`stock_sim/scan.rs`, hidden rest compares
  against the rest only): a separate finding, not in this issue's done line;
  it changes the move of a gouge text.

**Cost to change later.** `over` is in the cached-path file format
(`OperationDto.cache`), with a serde default: a cache saved before #7088
reads `None` and shows the old text until the path is generated again.
