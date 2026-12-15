## #7023 - Catalog Add and category counts stay in view at the initial width

**Decided.** The category row gives its count room first and cuts the name
to the room that is left (the full name shows on hover). The Catalog table
asks the name, type and holder columns for less room, down to 44 px each,
only when the columns do not fit the width. The mark column with the Add
button then stays in view. No control is hidden.

**Why.** At 1280 x 720 the table was 60 px wider than its pane. The table
scrolls sideways, so the last column with Add was cut to its first 12 px,
and the longest category name ran under its count.

**Dropped.**
- A fixed smaller minimum for the name column: it would shorten names at
  wider windows without need.
- Hiding the Gauge or Recipes column at a narrow width: this hides data.
- A wider library window: the window already fills the room left of the
  Properties pane.

**Cost to change.** One function (`columns` in `list.rs`) and one row
function (`row` in `categories.rs`).
