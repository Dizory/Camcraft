## #7523 slice 3 - Rotary Guided takes a flat end mill and a bull nose

**Decided (recommended option taken unattended).**

1. This slice opens **Rotary Guided** only (`tool_law::ROTARY_GUIDED`).
   It is stacked on slice 1 (#8010, Rotary Parallel: the contact model
   and the seat) and on #8018 (the Rotary Guided and Flow leads read the
   whole tool column), and merges after both. Rotary Flow is slice 2, a
   separate pull request; Rotary Contour and Offset and the five-axis
   kinds keep their ball door.

2. **What the generator assumes, and the contact model.** The Rotary
   Guided kernel plans BALL CENTRES: the guides' twist, a pass family
   spaced on the pushed-out ball centres, the swept-ball proof
   (`rotary_guided`). With a flat end mill or a bull nose the kernel is
   run unchanged with a ball of the cutter's own diameter and the real
   flute, shank and holder (`rotary_guided_shaped::ball_of`), and every
   point it states is then seated for the real cutter by slice 1's seat
   (`rotary_parallel_shaped::Seat`, unchanged): the point stays on the
   radial through its ball centre with the same pose and moves out along
   that radial until the face, the rim or the corner rests on the mesh
   (`rotary_shaped_drop`). Every move between seated points is proved
   never to carry the real cutter (and a shank wider than it) deeper
   than the seat's depth into the part, split where it is not, cut as a
   step where the seat jumps, or refused by name; every rapid is proved
   clear. Slice 1's decision file has the geometry, the proofs and the
   depth (0.002 mm, or the chord budget if smaller; less for a bull nose
   at a small tolerance). The chord budget is a quarter of the
   operation's tolerance (the kind has no chord tolerance of its own).
   - The seat takes a non-round section: its drop reads the facets, not
     a meridian, and the ball kernel's passes are one law on every
     section (slice 1 refused non-round parts only because Rotary
     Parallel plans them with a different pass law, the wrap passes).
     The oval, flatted and keyed bars are pinned with a gouge checker.
   - Ball-nose behaviour is unchanged: the ball takes the old code path;
     the seat runs only for a flat or bull-nose tool.

3. **One long chord across a flat.** The seat proves each move in
   pieces of at most half the cutter radius. Where those pieces lie on
   one line at one pose (a pass across a flat, the A axis held), they
   are joined back into one chord (`rotary_guided_shaped::joined`): each
   piece was proved, and together they sweep the same cutter over the
   same line, so the joined chord needs no new proof. The meeting point
   may stand at most 1e-9 mm off the joined chord. This keeps the
   maintainer's preference of one long chord across a flat (#7169's
   Route A). Turns, bends, rapids and feed changes are never joined.

4. **Verify reads the real cutter.** Rotary Guided is a `Mode::Rotary`
   kind: slice 1 already routes a flat or bull-nose cutter under that
   mode to the posed sweep of #7520 (law (f)), so a rim or a corner
   inside the part is a `Gouge`, and the rest is `RestUnjudged`, which
   holds the post by name. Nothing in the verifier changes here; the
   app tests pin that the Guided program is swept on the real cutter at
   a tolerance of 0.01 mm, and the mutation "the ball program used for
   a flat tool" turns them red with a `Gouge`.

5. **Refused by name for a flat or bull-nose tool** (motion
   `rotary_guided_shaped::refuse`, pinned in
   `rotary_guided_shaped_tests.rs` and through the app in
   `rotary_guided_flat_tool.rs`):
   - a lateral shift (the seat stands the cutter on the radial through
     each ball centre; a shifted pose is off it);
   - a stock to leave (the kernel plans a ball grown by it);
   - a stepdown or a max passes (the levels are laid and proved for a
     ball);
   - the tangential pass lead (its arc keeps the pass's pose while the
     tip moves along the pass, so on a twisting pass its points stand
     off the radial the seat needs; #8018's column read reads the ball
     stand-in there, not the flat's corner below the ball centre);
   - "Do not touch" items (their keep-out is built around a ball);
   - stock that goes on past an end of the model (the kernel stops its
     passes at that end's plane, where the flat face would cut the held
     stock deeper than the ball);
   - the kernel's link styles and bands, which the operation does not
     offer.
   Lead and lag stay refused for every tool on this kind, as before.
   The guide end-rim refusal (a guide that is an end loop or rim) is
   unchanged. The app reads the kind's settings by their project-file
   names (`tool_law_guided.rs`) and refuses by name every one that the
   list there does not know, so a setting added later is never dropped
   without a word for a flat tool.

6. **The seat's words.** The seat names Rotary Parallel in its own
   refusals (a constant of slice 1's module). This slice does not change
   the shared seat: a refusal of the seat that starts with that name is
   given this kind's name (`in_this_kind`). A kind parameter on the seat
   is a change to the shared contact model, left to its owner (the
   Rotary Flow slice needs the same).

**Dropped.**

- Seating the tangential lead: needs the seat to take a held pose that
  is off the radial, a change to the shared contact model.
- Planning new passes for the flat tool (constant-azimuth passes): a
  larger change; the ball's passes with a seated contact are proved
  here.
- Measuring the rest, so a flat program can post: the next slice of the
  rotary half for every kind.

**Cost to change later.** Small: `rotary_guided_shaped` is one entry
point over the unchanged ball kernel and the unchanged seat. Lifting a
refusal means proving that option's moves through the seat.
