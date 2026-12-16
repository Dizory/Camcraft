# 5962 slice 8: the operation page keeps to its pane

Issue #5962, slice 8. Bug: on an operation page at 1280x720 the button
"Delete operation" is cut off at the right edge of the Properties pane, and
fields run to the edge without a right border.

## Cause

A row that is wider than the pane (a dropdown with a long shown name, a pair
of radio buttons) widens the content rect of the page. egui never shrinks a
ui below its content, so each later row, the scroll area and the action bar
take the wider width. The action bar puts "Delete operation" at the right
edge of that wider rect: past the pane.

## Chosen

- `layout::pane_room` gives the room of a ui cut at the right edge of the
  pane (the pane notes the edge each frame). It gives `None` while the ui keeps to
  the pane, so a normal page draws as before and keeps its widget ids.
- A kit row (`kit_row::row`) and the action bar (`status::action_bar`) draw in a
  child ui of that room when the page was widened. Their fields and the
  destructive verb stay inside the pane.
- `kit_dropdown` cuts a long shown name to its column (truncate wrap mode),
  so a dropdown no longer widens the row.
- The accessible tree reports the pane's own rect, not the widened one, so a
  test can tell a control that lies outside.

## Pinned

`tests/op_pane_width.rs` walks every operation page and tab (and the plan-B
fold groups) at 1280x720 and at 1366x768. Each action-bar button and each
input must lie inside the Properties pane. Three mutations turn it red: no
pane room (38 controls out), an unclamped action bar (24), and a dropdown
without truncation (16).

## Dropped

- Wrapping every row's controls onto a next line (`with_main_wrap`): the
  spindle row grew past the pane on each Feeds page.
- Capping the width of the scroll area only: the widened rows stay.
- A change of the label column width in `layout/form.rs`: the test stays
  green without it.
- The radio pair rows ("The part is", "Hand") are not changed here: the
  segmented and dropdown change of #6302 (PR #7329) replaces them.
