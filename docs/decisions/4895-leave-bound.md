## #4895 - The clearing leaves between 0.1995 and 0.205 on the walls, outside the corners (Q13)

**Decided.**

- Lower bound: each clearing move keeps the tool at least the leave minus
  0.0005 from the finished walls (0.1995 for the leave 0.2; control 4).
- Upper bound: on each wall sample outside a corner place, the material
  left after clearing is at most the leave plus the fit tolerance (0.205
  for the controls).
- A corner place is the disc of one tool radius about a concave corner
  (`4895-load-limit-check.md`). There the finish lap takes the rest; the
  finish stage refuses a lap that would cut more than the leave plus the
  tolerance outside the corners (`FINISH_UNCLEARED`).

**Why.**

- Decision 11: the strategy leaves exactly the stock to leave. "Exactly"
  needs two bounds.
- The clearing region is the pocket minus (tool radius + leave), so the
  last loop lies on the leave by construction. The only error is the arc
  fit (0.005, decision 12).

**Dropped.**

- A lower bound only: the finish lap could meet much more material than
  planned and break the load limit.
- A bound of 0.2 exactly: the arc fit makes small differences.

**Cost to change later.** Low. Two asserts.
