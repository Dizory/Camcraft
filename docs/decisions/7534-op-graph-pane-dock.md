## #7534 - the Operation graph becomes a dock panel under View > Panels

The maintainer tested head f78aa1309 on his Windows build and found three
defects: (1) the graph is not an egui-snarl graph like the sheet metal
editor; (2) the window cannot be resized well and cannot be docked; (3) the
toggle is in the debug area of the status strip, not under View > Panels.

**Decided.**
- The pane is a normal dock panel (`Tab::OperationGraph`, panel kind
  `camcraft.operation-graph`, instance `operation-graph`), with the same
  spec as the other side panels: it docks left, right and bottom, floats,
  resizes, closes, folds and joins a card as a tab. It opens the first time
  as a tab beside Properties, like Machines, AI Chat and Debug info. This
  replaces the kit window of the first head and fixes defect 2.
- The toggle is the row "Operation graph" of View > Panels (both the menu
  bar submenu and the ribbon's Panels door), with a checkmark that follows
  the dock (`Panel::OperationGraph`, `PanelsOpen::operation_graph`). The
  status strip door is removed. This fixes defect 3.
- The setting "DEBUG Operation graph" stays, with the same `prefs.json` key
  (`debugOpGraph`, written only when on) and default OFF. The issue asks for
  a pane that is hidden while the setting is off. The setting now lists the
  row under View > Panels; it no longer adds a status strip door. While it
  is off, the row is not listed, and the workspace closes the panel on each
  frame (so a saved panel setup that names it cannot build it). Turning the
  setting off closes an open panel. A `prefs.json` from the first head reads
  the same.
- The panel is closed on a fresh State and after Reset layout.

**Defect 1 is not in this PR.** `egui-snarl` is not in the Camcraft
workspace: it is only in the separate sheet metal editor project, as a
vendored and patched copy. Adding it is a new dependency, which the issue
and merge loop condition 5 give to the maintainer. One ASK with the plan is
on #7534. The canvas stays the plain egui painter until the answer.

**Why.** The panel engine already gives dock, resize, float and tab to each
kind in its registry, so a new kind is the smallest correct change. Keeping
the setting keeps the issue's rule (pane not visible while off) and the
prefs file unchanged.

**Dropped.**
- Listing the row always and dropping the setting: against the issue text
  (hidden while the setting is off).
- A hand-made pan, zoom and node drag canvas instead of egui-snarl: the
  maintainer asked for the snarl editor, so this work would be replaced.

**Cost to change later.** Removing the setting gate is one filter
(`layout::listed`) and one check in `Workspace::settle`. A snarl canvas
replaces only the body of `operation_graph.rs`; the panel wiring stays.
