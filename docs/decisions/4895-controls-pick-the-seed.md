## #4895 - The four controls give the entry point S as a user pick

**Decided.** Each control law test gives S as a user pick: X0 Y0
(control 1), X0 Y28 (control 2), the point of control 4 (X29.1395
Y-11.8237). Control 3 waits for open question Q3 of the design. The seed
check (inside the region, helix room) runs on each pick. The rule that
computes S when the user picks none is its own issue.

**Why.**

- Decision 6 of #4895 makes the pick allowed and checked. The controls then
  test the pick path.
- The issue gives S for the controls, but not the rule that finds S. A
  test that depends on an unknown rule fails for the wrong reason.
- Decision 9: a different strategy or a broken constraint fails. A
  different S is neither; it only moves the readings.

**Dropped.**

- Invent a seed rule that gives X0 Y28 and -30 deg: there is no source for
  it.
- Test the controls without S: the readings then depend on the seed rule.

**Cost to change later.** Low. When the seed rule exists, one more test
runs each control without the pick.
