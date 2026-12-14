# 3124: a machine file states the coolant that new operations start on

## The key is `tool_station.default_coolant`

Chosen: an optional word next to `coolants`, on the head's tool station
(or at `tooling.default_coolant` beside a list kept at the tooling root).
It takes `Off`, `Flood`, `Mist`, `Air` or `Through-tool` (the coolant names
the posts read, case-blind; `Through-spindle` reads too).

- Unstated or `null`: the old rule (`CoolantMode::machine_default`, "Flood
  wins") stays, so each other shipped and user file reads as before.
- A word that is not a mode, a value that is not a string, or a mode that
  the coolant list does not code refuses the file by name. A new op never
  starts on a coolant that its own post would refuse.
- `Off` is always good: it asks the machine for nothing.
- The machine editor keeps the key (it writes unknown keys back as read).
  It shows no field for it yet. A user edits it in the file.

Dropped: a document or application preference (the coolant is a fact of
the machine, and the issue asks for the machine file); a change of the
"Flood wins" rule itself (it would move the default on industrial files
that list Flood beside Air).

## Which files declare Off

Chosen: the six files the issue names (Grbl 3-axis, grblHAL 3-axis, TinyG
3-axis, Sienci AltMill 2x4, 4x4, 4x8) and also grblHAL 4-axis. The 4-axis
file is a grblHAL router with the same Flood M8 / Mist M7 list, and the
issue says "the grblHAL files declare Off".

Not changed: the router files with no coded coolant list (Shapeoko,
X-Carve, WorkBee, FluidNC 3040, Genmitsu 3030). They keep the old rule.
That is a separate question (what a Flood op posts on a machine that
states no codes), not this issue.

Existing documents keep the coolant that each operation stores. Only a new
operation reads the default.

Cost to change later: one word in each file.
