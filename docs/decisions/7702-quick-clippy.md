## #7702 - The quick tier plans clippy, so a green quick record covers -D warnings

**What was decided.** `cargo xtask gate quick` now plans one step named
`clippy -D warnings` for the crates its diff touches. It is the batch step,
with the same name and the same arguments:
`clippy -j 6 -p <package>... --all-targets -- -D warnings`, where the
`-p` list is the crates the quick plan already runs a step for, in plan
order, instead of all of `plan::CLIPPY`. The step is planned once, last, and
`--only clippy` selects it alone as it does in batch; a diff that reaches no
crate plans no lint step at all.

**Why.** A green quick record did not cover `-D warnings` (#7702). On PR
#7679, head `b24bef400`, the quick record was green and
`cargo clippy -p camcraft-ui --all-targets -- -D warnings` was red with 7
errors, so the reviewer spent a full round trip on warnings the author's own
gate could have reported. The tier law says the author runs the touched
tests and the reviewer reads the record instead of running them again
("A review runs each test one time"); a record that omits the lint breaks
that law in the one direction that costs a round trip. The change tightens
the gate and loosens nothing: no step is dropped, no limit is raised, and no
tier selects fewer steps than before.

**Order: last, as in batch and release.** Quick runs its steps one at a time,
so the position costs no wall. The per-crate `--no-run` build reports a crate
that does not compile before its lint does, and clippy needs a successful
compile anyway. It also keeps the per-crate test steps of the plan in the
order they had, so a red record still reads the same from the top.

**Measured cost.** With a warm target the clippy step took 3 min 19 s against
a quick wall of about 7 minutes, and it can run beside the build when the
tier runs its steps in lanes. The quick wall of a diff that touches a linted
crate therefore grows by up to that 3 min 19 s when the steps run one at a
time; the issue's "≤ 5 min" target row in `docs/process/testing.md` was
already under the measured wall before this change and is left as it is.

**Scope kept as it was.** The lint covers the crates the quick tier builds,
and nothing else: `plan::CLIPPY` has no `xtask`, so a diff that touches only
`xtask/` gets its unit tests and no lint step, exactly as batch does today.
A crate whose diff reaches only skipped heavy tests is still built by quick,
so it is still linted.

**Dropped: option 2, document only.** Record in `docs/process/testing.md`
that quick does not cover clippy and have the reviewer run the lint by hand
at review. It costs no gate time, but it pays 3 min 19 s of a reviewer's
time per touched crate on a machine with a cold target, it makes each review
run one more command than "A review runs each test one time" wants, and it
leaves the author's record with a hole that the next lint failure explodes
into, which is the round trip #7679 spent.

**Cost to change later.** Dropping the step again returns a quick record to
its older wall and puts the lint back on the reviewer. Making it one step for
each crate costs one more cargo start for each touched crate. Adding `xtask`
to the lint scope would lint the gate's own code for the first time and
should come as its own change, with the fixes it needs.
