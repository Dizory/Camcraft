## #7176 - Rotary Guided stops each pass before a steep end face

**Decided.** A Rotary Guided pass that meets a steep step it never comes
back from stops at the last grid station before the step. "Steep" is the
jump guard's own test: the radius changes by more than the ball radius
between neighbouring stations. "Never comes back" means that every station
on the step's low side, to that end of the row, stays more than one ball
radius under the step's top. The step and everything on its low side are
left uncut. One note gives the count, the range of stop stations, and the
first six stops (pass, axial station, radius change). A pass also stops
before a station where the ball would cross the rotation axis, but only
when everything past that station, to that end of the row, is air or more
such stations, and the pass keeps a station before it. A second note says
where. A step the pass comes back from (a flight, a flute, a closed pocket)
stays in the row, and `guard_row` refuses it with its old text.
`guard_row`, `refuse_window_jump`, the contact guard and `prove_path` are
unchanged. They read every station that the pass keeps. The stop is
applied in `Field::row`, so the spacing search reads only the kept
stations as well.

**Why.** The issue offers two options. Option 2, axial limits, already
exists: the "Axial window" group on the Rotary Guided page
(`RotaryGuidedParams::window`). But the default area, the whole model,
still refused at any steep end. Option 1 is the one that makes the default
program generate, and the issue lists it first. "Comes back within a ball
radius" is what separates an end face from a flute crossing, and the issue
asks that a flute crossing keep its refusal text. The radial pose cannot
cut the step itself, so leaving it uncut and saying so is the Prime
Directive's "incomplete, named" state.

**Dropped.**
- Splitting the pass at the step and cutting both sides, with a Lift link
  between them. This is how an air gap is handled. It would cut the
  smaller diameter past a shoulder, but also scattered strips down an
  angled face. The issue says the end face is work for another operation.
  If a shoulder needs the far side, the axial window gives it today.
- Keeping the jump as a refusal with new text ("a steep end face" instead
  of "a flight or a flute"). The program would still not generate.
- Treating every axis crossing as air. A neck thinner than the ball inside
  the part would go uncut without a refusal. Only a crossing at a bare end
  of the row stops the pass.

**Known effect.** The side the pass keeps is the high side of the step.
On a part whose larger diameter is the short end (a flange on a long
shaft), the long shaft past the flange's face is left uncut and named in
the notes. Machine it with a second Rotary Guided operation whose axial
window covers it.

**Cost to change later.** Small. `rotary_guided_pass::stop_at_steps` is a
pure function of the row's radii with its own unit tests. To cut both
sides, return the gap instead of a range and let the walk split there.
