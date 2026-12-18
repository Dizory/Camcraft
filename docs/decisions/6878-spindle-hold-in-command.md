## #6878 - the spindle hold rides the ChangeTool command

**What was decided.** The hold of a stated speed to the mounted machine's
spindle maximum moved from the GUI's spindle row into `ChangeTool::new`
(`commands/tool_hold.rs`). The command stores the held speed and carries
the note; the UI status line and the MCP `edit_tool` reply (`note` key)
show the same line. The GUI's tool row drops its `hold_to_machine` call.

**Why.** The issue's Done means: the UI and MCP store the same rpm for
the same input on the same machine, and the note shows in both. Before
the fix the GUI floored the typed speed while MCP `edit_tool` stored the
speed as stated - the same input stored a different speed on the same
machine. The pin `spindle_hold_*` in `app/tests/mcp` ran red on the
baseline: both paths stored 12000 rpm on a machine whose maximum is
10000.

**Considered and dropped.**
- Feed scaling (the #6537 catalog clamp scales the feed to keep the chip
  load): dropped - the GUI's edit hold keeps the feed today, and the Done
  means pins the rpm. The catalog-add clamp keeps its own rule (#6537).
- Holding in `judged`, `assembled` and `seeding` (the ReshapeTool,
  assembly and material-seed constructors): dropped - outside the issue's
  scope; those paths keep their current behaviour and the machine check
  still holds an over-limit post.
- The per-operation spindle override row (`EditOperationSpindleRpm`):
  dropped - a different command; its row keeps its hold. One later issue
  can unify it the same way.
- Refusing an over-limit edit instead of holding: dropped - the GUI holds
  today, and the issue asks to move that hold into the command, not to
  change it.
- Holding to a maximum below 1 rpm: dropped - such a maximum holds no
  usable speed; the tool stays as stated and the machine check holds the
  post (the GUI's old hold would have stored 0).

**Cost to change later.** The hold is one method (`ChangeTool::hold`)
called from `ChangeTool::new`; moving it back to a row, widening it to
the other constructors, or scaling the feed is a local change plus its
pins (`spindle_hold_*` tests).