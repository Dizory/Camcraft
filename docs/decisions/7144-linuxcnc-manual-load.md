## #7144 - LinuxCNC manual-load tool stops (`manualLoadTools = true`)

**What was decided.**

- `assets/posts/linuxcnc.cps` declares `manualLoadTools = true` and implements
  `onToolChange(number, name, manual)` + `unloadManual(lift)` using LinuxCNC's
  `(MSG, LOAD T<n> <name> BY HAND - NO TOOL CHANGE)` / `(MSG, REMOVE T<n> <name> BY HAND)`
  messages and `M0` program stops, omitting `Tn M6` for hand-loaded tools.
- Shipped LinuxCNC first in its own PR (`Refs #7144`) rather than modifying all
  14 `M6` posts in one diff.

**Why.**

- LinuxCNC uses the same RS-274/PathPilot `(MSG, ...)` + `M0` dialect as
  `assets/posts/tormach.cps` (#7127), and `#7144` asks to add posts one post
  at a time from each dialect's own message and stop syntax.
- Keeping this PR scoped to `linuxcnc.cps` keeps the safety-floor post diff
  small and leaves the remaining `M6` posts open on `#7144`.

**What was considered and dropped.**

- Modifying all `M6` posts in one PR: dropped to keep each post dialect review
  small and focused.
