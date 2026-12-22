## #8065 - a setup or operation name with a control character is refused at each door

**Decided.** The rule of #8000 (`camcraft_tools::tool_name`) takes what the
name names (`Named::Tool`, `Setup`, `Operation`), so one function holds it.
`CreateSetup`, `CreateOperation`, `PasteOperation` and the project load of a
setup or an operation call it. The load refuses the file and says where to
remove the character, as for a tool.

**Generated operation names.** A new operation name comes from the caller, or
from a fixed kind label and a number (`Face1`, `Face to size`). Two are made
from another operation name: the spot drill of a hole pattern (`<name> spot`)
and a paste (`<label> Copy`). No model, sketch, DXF layer, recipe, pattern or
hole group text enters an operation name, so the refusal stops no flow that
had clean input.

**Why.** A name is the text of one `PARAM` record. A line break in it adds
records.

**Dropped.**

- A silent repair at load, for the reason #8000 states.
- A second rule in `app` for setups and operations: two rules can drift.

**Cost to change later.** One function. A project that holds such a name does
not open until the name is corrected in its file.
