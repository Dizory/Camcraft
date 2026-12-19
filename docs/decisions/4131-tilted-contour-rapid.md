## #4131 - The first capped wall dive takes the one engage path

**Decided:** on a clipped Contour piece whose lead was refused in a tilted
frame, the first engagement goes through `contour_step::engage_level`, as
every other first engagement does. The stock cap reaches it as the material
top of a local copy of the contour parameters
(`Approach::material_top`). The asked Ramp then ramps from the plunge height
over the cap, a Helix stands down to that ramp with its note, and a graze
names its stand-in, posts the centre-cut refusal and pecks, each over the
cap. A later piece keeps its capped `ring_dive`, which names a stand-in
for the asked entry (`contour_stand_in_dive`).

**Why:** the review of PR #7028 found that the separate capped branch
posted a bare rapid and plunge, so an asked Ramp, Helix or Arc entry
changed with no note. One engage path closes that class: a later fix to
the engage laws reaches the capped dive too.

**Dropped:** keep the separate branch and add only a stand-in note. It
names the change, but it still drops the ramp the user asked for, where
the wall-side ramp stands, and it keeps a second copy of the engage laws.

**Cost to change later:** low. The cap is one `material_top` value on a
copy of the parameters, inside `contour_avoid_piece::push_open_piece`.
