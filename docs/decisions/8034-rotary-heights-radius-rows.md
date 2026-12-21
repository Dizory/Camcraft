## #8034 - The rotary Heights tab shows only the heights the program reads

**Decided.**

- Rotary Contour, Rotary Parallel and Rotary Offset hide the **Clearance Z**
  row while their **Clearance radius** is on. The stored Z stays in the draft
  and the row returns, with its number, when the radius is switched off
  (`rotary_heights.rs`; the Offset arm in `rotary_page.rs`).
- **Top Z** and **Bottom Z** stay beside a Top radius or Bottom radius. The
  generators read them there.
- A height row whose title ends in " radius" (Rotary Flow and Rotary Guided:
  Clearance radius, Retract radius) echoes `(= R ..)`, not `(= Z ..)`. The
  number is the same (`radius_letter` in `heights_page.rs`).
- Display only: no toolpath, post, refusal, MCP tool or project file changes.

**Measured** (`crates/app/tests/rotary_height_rows_8034.rs`, a bar laid along X,
tool BN-0600, each op generated twice with only the one Z changed):

| Kind | Clearance Z, radius off | Clearance Z, radius on | Top Z, Top radius on | Bottom Z, Bottom radius on |
|---|---|---|---|---|
| Rotary Contour | read | same program | read | read |
| Rotary Parallel | read | same program | read | read |
| Rotary Offset | same program (never read) | same program | read | no Bottom radius |

- The Clearance radius replaces Clearance Z: the farthest rapid stands at the
  radius, whatever the Z says.
- Top Z and Bottom Z are stations along the axis. A Top or Bottom radius is a
  band about the axis. They are two dimensions and both reach the generator,
  so hiding Top Z or Bottom Z would hide a number in use. They stay.
- Rotary Offset never reads Clearance Z, with the radius on or off (its
  clearance is the shifted ladder's own). The row is kept while the radius is
  off, as before: removing it there is a separate question (follow-up, not
  filed).

**Why hide, not switch off.** The ui rules and the page tests do not ask for a
row that is shown and dead. The Clearance radius row sits on the same tab and
says what is in use.

**Not changed.**

- The Retract Z hop of Contour and Parallel (a Retract radius replaces it the
  same way) and the retract-versus-clearance note: not in the issue; follow-up,
  not filed.
- The guide section on height cylinders (#8023) says the Z row still shows.
  That sentence is now wrong where the radius is on; the two PRs touch
  different lines and the second to merge adjusts it.
