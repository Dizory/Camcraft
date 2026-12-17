## #6939 - A built-in ER collet clamps one millimetre below its nominal

### Option A: the nominal bore is the top of a one-millimetre band

Chosen: a built-in ER collet (`builtin:collet:`) of nominal bore `d` clamps a
straight or Weldon shank from `d` down by 1 mm, and not below that series'
minimum in `ER_SIZES`. The smallest nominal that clamps wins when two bands
meet. A user collet and a plain bore (shrink, hydraulic) stay an exact size,
within the existing 0.02 mm slack. A shank no collet clamps is still refused
by name.

Why: `set_tool_holder` already accepts the shank through the holder's
min/max, and conversion then refused every non-whole millimetre (the 6.35 mm
shank in the ER20 test). The issue leaves the mechanism to the maintainer:
option A (a clamp range) or option B (add inch collets). A is the smaller
change. The in-repo series table states only the smallest and largest
nominal, not a collapse, so the band is the issue's "about 1 mm smaller".
No outside standard text was read. ER50 is in the same table and has no
other number, so it uses the same 1 mm.

Dropped: option B (new inch collet rows). It would add catalog parts the
series table does not list, and a 6.35 mm shank would still miss every size
that is not one of those added rows.

Cost to change later: small. The band is `ER_COLLET_COLLAPSE_MM` in
`holder_library`. A per-series collapse, or inch collets, replaces that
constant and the built-in id check.
