## #6877 - The sheet job's through-cut allowance is never pre-filled

**Decided.** The Setups page's sheet-job checklist no longer offers 0.3 mm.
A fresh checklist shows the allowance row as an empty field with the hint
"not stated". A number from 0 to 5 mm, typed and committed (Enter, Tab or
focus loss), states it; after that the row is the normal number field.
Apply runs `sheet_job::stated_allowance`, the one app rule that MCP's
`set_sheet_job` also runs: with no stated allowance it refuses with
`sheet_job::ALLOWANCE_UNSTATED` and queues no command. A stated job (one
the setup already holds) opens with its own allowance shown as stated.

**Why.** The allowance is the depth that a cut may go into the
spoilboard, and the post uses it as a refusal limit. A value chosen by the
front end is a limit that the user never set. MCP already required it; the
UI now follows the same rule, in app.

**Dropped.**
- An app-owned suggestion with a confirm button: still a number that the
  user did not choose, and one more control. An empty field is the plainer
  form of "never assumed".
- `allowance: Option<f64>` in `SheetJob`: it would change the project file
  and the command for a question that only the front ends ask.

**Cost to change later.** Small: the rule is one function in
`crates/app/src/sheet_job.rs`; a suggestion could be added to the empty
row without touching MCP.
