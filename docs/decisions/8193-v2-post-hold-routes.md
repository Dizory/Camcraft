## #8193 - one test for each post route of a V2 path

**Decided.** The six route tests live in
`crates/app/tests/view_prefs/planner_compare_post_hold.rs`, a child of
`planner_compare.rs`, and use its roughed round pocket: `Op0` is a v1 2D
Pocket that alone would post, `Op1` is the 2D Contour planned under
DEBUGGING V2 PATHS. Each test reads the one hold line
(`posting_review::experimental_problem`) in the refusal of its route, and
reads that no NC file was written. The CLI test runs the `camcraft-cli`
binary (`process`) and reads the line in its output.

The window's post job (`posting::job::check` on a `Staged` copy) is read on
the reopened project of test 6, not on the world with the switch on. The
switch (`PlannerChoice`) is a session value that a document copy cannot
hold (`document_copy::census`), so a world that has the switch set is not
copied: the window posts in place (`refusal::post_mounts`,
`refusal::post_per_op`), and tests 1 and 2 read that this is so. An opened
project has no switch value, so the job copies it, and the copy holds the
path.

**Why.** The issue asks for one test for each route, with the line that
names the operation and the switch. Reading the job route where the window
really takes it keeps the test true to the shell.

**Dropped.** Calling the in-process `cli::run`: it returns only the exit
code, and the issue asks for the refusal text. Turning the switch off on the
same world to reach the job: the switch value stays on the world (off), so
the copy is still refused, and the reading would not be a route of the
shell.

**Cost to change later.** Low: tests only.
