## #2886 - Fanuc fine boring: G76 Q only along the machine's stated shift direction

**Decided.** The Fanuc mill post (`fanuc.cps`) declares `fineBoring` and
writes a fine bore as `G99` / `G76 X Y Z R Q P F`, one whole block for each
hole, then `G80`. `Q` is the length of the operation's shift, positive.
The machine file states the direction that the control shifts its G76, as
`spindle.fine_bore_shift`: `"+X"`, `"-X"`, `"+Y"` or `"-Y"`. The post writes
G76 only when the operation's shift lies along that direction, with the same
sign. It refuses by name: an unstated or unknown direction; a shift in the
opposite sign, along the other axis, or slanted; a shift that rounds to zero
in the output unit; a chain with no shift; and a fine bore under G68 control
rotation. `P` is always written on G76 (`P0` for no dwell). Every other
control keeps its by-name refusal.

The shift direction, from the spindle orient position: at the bottom the
control stops the spindle at its orientation position and moves the tip by
`Q` in the direction that its parameter No. 5101 sets. The program cannot
state that direction. The bar must be clamped with its tip pointing away
from that direction at the orientation position, and the operation's shift
(the X and Y that the user states) says the same thing in program axes. So
the post accepts the operation only when the two agree.

**Why.** The issue's own plan for Fanuc: "The post can write `Q` only when
the machine file states that direction, and only when the shift of the
operation agrees with it. A different direction is refused by name." A
wrong direction pushes the stopped tip into the finished wall on the rapid
out (safety floor). `P0`: `P` is modal in the canned cycles, and an earlier
G82 or G89 dwell must not stay in force on the fine bore. G68: the post has
no verified reading of how the control's shift direction turns with a
rotated coordinate system, so it refuses instead of guessing; Bake into XY
gives an unrotated program, where the check runs on the baked shift.

**Dropped.**
- Mazak and Doosan G76 Q in the same PR: the issue groups them with Fanuc,
  but each post has its own cycle code; Doosan's tapping code is also in
  work on another issue. Left refusing by name, for a later slice.
- Heidenhain Cycle 202 (`Q214`, `Q336`): the 11-21 test on the iTNC 530
  programming station verifies the syntax and the codes 0 to 4 for that NC
  version, but measures no shift direction, distance or spindle angle. The
  mapping from the operation's shift to `Q214`, and the spindle angle
  `Q336`, are not settled. Left refusing.
- Sinumerik `CYCLE86` and Mach4 `G76`: no word layout is settled in the
  repo. Left refusing.
- A Machines sheet row and the shipped machine files' `fine_bore_shift`:
  no maker's public data for the parameter setting of a shipped machine is
  at hand; the key stays unstated, and the Fanuc post refuses there.

**Cost to change.** Low. A new control family reads the same
`machine.fineBoreShift`; a G68 reading, once verified, removes one refusal.
