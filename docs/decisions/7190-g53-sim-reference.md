## #7190 - simulate_gcode takes the machine positions of G53, G28 and G30 as parameters

**Decided.** MCP `simulate_gcode` gets three optional parameters, in
machine millimetres: `work_origin_machine_mm` (the machine position of the
work offset zero, used by `G53` moves and frame changes), `g28_machine_mm`
and `g30_machine_mm`. They fill the parser's `ReferencePositions`. When a
program needs one that the caller did not give, the refusal keeps the
parser's line and code and names the missing parameter. With them, an
unmodified Tormach PathPilot program (`G53 G0 Z0`, `G30`, `T.. M6`) posted
from the same document simulates.

**Why.** A `G53 G0 Z0` goes to machine Z0. Its point in the work frame is
machine Z0 minus the machine Z of the work offset zero, and that value is
set at the control (probe, touch-off): neither the document nor the machine
file holds it. The `G30` spot is the operator's stored PathPilot preset
(`assets/posts/tormach.cps` says so too), also not in any file. A rapid at a
guessed height can hide a collision or report a false one, so the Prime
Directive allows only the true value or a refusal by name. The issue names
this route: "the tool should take it as a parameter and the error should
name that parameter".

**Dropped.**
- Read `G53 Z0` as "a retract to the machine's Z top" without a number:
  the simulator needs a work-frame Z for the next XY rapid; an assumed one
  is a guess.
- Take zero (`ReferencePositions::zero()`, as the CLI `check` does without
  `--wcs`): it places the retract at the work zero, inside the stock, and
  would report false rapid findings or hide true ones.
- Add a reference position to the machine file: the work offset zero is
  not a machine property, and the G30 preset is the operator's.

**Also decided: rapids before the first tool call.** With the positions
known, the same program then stopped at "the program moves before any tool
call": the post's first `G53 G0 Z0` and `G30` come before `T1 M6`. A
toolless section of rapids only is now not cut, and each of its lines is a
`rapid_not_judged` finding (no tool is loaded, so there is no cutter to
judge). A toolless section with a feed move still refuses the program.
Dropped: judging those rapids with the first tool (the tool is not in the
spindle yet), and dropping them without a finding (a silent skip).

**Also decided (review 6369659458): the machine travel of toolless rapids.**
The strokes do not depend on a tool. With a machine mounted, each toolless
rapid is judged against the machine travel (`MachineCheck::check_path`, as
for a tool section), so a wrong `G53` or `G30` value that leaves a stroke
is a `machine` finding on its line. The `rapid_not_judged` message now names
what is not judged: stock, part and fixture contact. Dropped: keeping the
skip and only saying in the message that travel is not judged (the check
needs no tool, so a skip hides a finding that we can give).

**Cost to change.** Small. A later document field for the machine position
of a setup's work offset (for example from a probing cycle) can fill
`work_origin_machine_mm` by default; the parameters stay as overrides.
