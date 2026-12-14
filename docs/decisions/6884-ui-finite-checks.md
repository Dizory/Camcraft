## #6884 - the finite and range checks move from the pages into the commands (WP09 of #6875)

**What was decided.** I checked each site of the audit against the
constructor of the command it feeds. The audit's unknown - "whether each
matching command already refuses NaN" - is answered per site:

| UI site | the check | the command | the constructor before this PR |
|---|---|---|---|
| `state_wcs.rs:70` | roll/pitch/yaw finite | `SetWcsOrigin` | **no**: the page turned the degrees into a quaternion first, and `quat_from_euler` drops a non-finite axis to the identity |
| `state_wcs.rs:86` | the same | `SetWcsAtCircleCentre` | **no**, the same way |
| `state_move_by.rs:21-30` | drag distance finite | `MoveModel` | yes (`check_location`: "placement must be finite") |
| `state_move_by.rs:41-44` | ring angle finite | `MoveModel` | **no**: `quat_from_axis_angle` drops a NaN angle to the identity |
| `move_drag::document_target` | target position finite | `MoveModel` | yes |
| `turn_drag::document_target` | angle and target finite | `MoveModel` | **no**, the same way |
| `state_fixture_library.rs:196` | datum angles finite | `InsertFixture` | **no**, the same way |
| `state_fixture_turn.rs:22` | place-draft angles finite | `MoveFixture` | **no**, the same way |
| `viewport_bar_controls.rs:113-176` | typed field finite | `MoveModel` | yes for the value, and no page copy is needed |
| `state_sheet_job.rs:17` | not a finite or range check | `SetSheetJob` | the active-setup gate; `sheet_job::invalid` already owns the range |

1. **The angle law becomes one app predicate**,
   `commands::from_euler_degrees` and `commands::about_axis`
   (`crates/app/src/commands/angles.rs`). The two quaternion builders in
   `camcraft-geometry` return the identity for a non-finite axis, so a NaN
   angle cannot be caught by a constructor that is handed the finished
   quaternion: by the time `SetWcsOrigin` or `MoveModel` sees the pose, the
   NaN is already an unrotated frame. The law therefore goes where the
   angle is turned into a quaternion, and that conversion moves into `app`.
   Every caller asks the same predicate: the two WCS arms, the Model page's
   move, the Fixtures page's place draft and library insert, the ring drag,
   and the MCP `set_wcs_from_features` tool (which kept its own copy).
2. **The duplicate page checks are deleted** where the constructor already
   refuses: the drag distance in `move_model_by`, the target-position test
   in `move_drag::document_target`, the typed field's finiteness in
   `checked_input`. A NaN or an infinity typed or dragged now reaches the
   command and comes back as its own named refusal, on the same status line.
3. **The constructors are pinned** where the refusal already existed and
   had no test: `SetWcsOrigin`, `MoveModel`, `MoveFixture`, `TurnFixture`,
   `InsertFixture`, `SetSheetJob` each refuse NaN, an infinity and (for the
   sheet job) the value outside its stated range.
4. **The zero guard stays in the bar** (`checked_input`), and so does the
   text parse. The parse is about the field's text, which no constructor
   can see. The zero guard saves an empty undo step - it is not a safety
   law, and `MoveModel` must keep accepting a move that lands a part where
   it stands (a locate does exactly that).
5. **`state_sheet_job.rs:17` is not a finite or range check.** It is the
   S6 early-feedback copy of the app's active-setup gate, which the audit's
   own S6 list keeps. `sheet_job::invalid` already refuses a non-finite and
   an out-of-range job, and it is called at construction.

**Why.** A Prime Directive law that lives only in a page is a law that the
next caller loses. The audit found six of the ten sites where the page was
the only guard, and each of them guarded a value that a geometry helper
would silently replace with the identity: a WCS that lands unrotated, or a
part set back onto its shown pose in an aligned setup, is a wrong answer
with no diagnostic. The constructor tests are what keeps the refusals from
drifting back out of `app`.

**Dropped.** (a) Giving `SetWcsOrigin` and `SetWcsAtCircleCentre` a
degree-taking constructor: it would be a second name for one law, and the
predicate is the chokepoint every caller already passes. (b) A
`MoveModel` refusal of a zero move: see point 4. (c) Changing
`quat_from_euler` or `quat_from_axis_angle` to return the identity's
absence (`Option`): the blast radius is every operation that builds a
rotation, and it is not what this issue asks for. (d) The bar's snap-step
bounds (`MIN_SNAP_MM`..`MAX_SNAP_MM`): those are ephemeral view state, not
a document write, and no command reads them.

**Wording.** One visible change: the Fixtures page's place draft used to
say "fixture not moved: the angles must be numbers of degrees" and now says
"fixture not moved: rotation angles must be finite", which is the app's own
text and the words the Model and WCS pages already use. Every other
refusal keeps its exact words, because each page adds its own verb to the
predicate's text.

**Pins.** `setups/finite_placement.rs`:
`set_wcs_refuses_a_non_finite_origin_or_rotation`,
`move_model_refuses_a_non_finite_placement`,
`move_fixture_refuses_a_non_finite_placement`,
`turn_fixture_refuses_a_non_finite_angle_or_a_fourth_axis`,
`insert_fixture_refuses_a_non_finite_datum_pick`,
`set_sheet_job_refuses_a_non_finite_or_an_out_of_range_job`; and
`commands::angles::tests::{a_non_finite_degree_is_refused_and_never_lands_as_identity,
a_non_finite_turn_or_a_fourth_axis_is_refused}`. `angles::tests::
a_non_finite_degree_is_refused_and_never_lands_as_identity` also asserts
that the builder alone returns the identity, so the guard's reason is in
the test.

**Cost to change later.** Small. The law is one 40-line app module; a
page that needs a new entry point asks it, and the two builders stay as
they are.
