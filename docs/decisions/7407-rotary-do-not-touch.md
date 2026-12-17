## #7407 - Rotary Guided and Rotary Parallel keep clear of "Do not touch" items (slice 1)

**What was decided.**

- **Split.** #7407 asks for two things: cut faces (the machining area) and
  "Do not touch" faces. This slice ships only "Do not touch", the safety
  part. Cut faces come in slice 2:
  - Rotary Guided's faces sit next to its guide chains.
  - Rotary Parallel on a part that is not a shape of revolution needs
    #7175 / PR #7328 first.
- **No new machinery.** Both kinds join `do_not_touch_applies`. That opens
  the paths that the other kinds already use:
  - the existing #2055 field (`AreaControls.do_not_touch`);
  - its command and its MCP tool;
  - the project file, which is not changed;
  - the Geometry tab group;
  - the live post gate;
  - the full-tool swept proof (`protect_path` → `AvoidSpec::hits_named`).

  An empty list writes nothing and reaches no new code (`avoid_spec` is
  `None`), so old projects and their NC stay byte-identical.
- **The kernels trim, and the proof decides.** A new module,
  `multiaxis::rotary_keepout`, judges every ball centre of a cut. It checks
  the ball and flute capsule, and the shank capsule, along the radial
  through that centre. Each check uses the exact segment-to-facet distance
  (`stock_sim::dist_seg_tri`), and a centre must keep this distance from
  every protected item: ball radius + clearance + `AVOID_PAD` + one 0.2 mm
  sample step. Each pass is cut where it crosses that line, with the edge
  found by bisection. The two kinds then link the kept pieces in their own
  way:
  - **Rotary Guided** clips its walked runs after the radial band, and the
    pieces take Lift links. A spiral end link that would cut near an item
    takes the Lift hop.
  - **Rotary Parallel** clips its laid-frame raster through the #2848 pick
    clip's own piece-and-plunge-marker law (`rotary_pick::clip_with`), and
    the radial relink links the pieces.
- **The links are read too.** Every link the kernel writes over a gap is
  read against the same keep-out: the Lift's retract, its index on the hop
  cylinder and its plunge (in the shared emitter, `rotary_flow_emit/keep.rs`),
  and every move of Parallel's radial relink that is not a kept cut
  (`rotary_avoid::laid`). A link that comes too near an item refuses the
  operation in the kernel, by name, with the remedy: raise the retract (and
  clearance) radius, or lower the clearance. A bare move number from the
  proof gave the user no remedy (pre-review S1).
- **The proof.** After that, `protect_path` proves every move against the
  same items with the whole tool, holder included, as it does for 3D
  Finish. Any move that is still too near refuses the operation by name.
  The rotary kinds skip the upright rapid lift, because their links are
  posed.
- **Notes.** The notes name each item that a pass stopped at, how many
  stretches stopped there, and where the first stop was. They also name the
  items that no pass came near. If every pass is inside the keep-out, the
  operation is refused by name.

**Why.** The issue says that a protected face the guard does not read is a
gouge risk. The swept proof is the existing #2055 law and it is not
loosened. The trim only keeps the common case, a pass that crosses a
protected face, from ending in a refusal. The trim reach carries one
sample step, so the ball and the low flutes stay outside the clearance
between two samples. That does not hold for the shank end: between samples
the radial turns, and a point L mm up the tool moves about L x 0.2 / rho mm,
more than the step. The proof covers the shank end there (its midpose
intervals), so the proof is still the guarantee.

**Dropped.**

- A new "avoid scope" field or enum. #2055 already holds the data, and the
  issue asks for reuse.
- Refusing any program that meets an item, with no trim. That is safe, but
  then a pass that crosses a face could never stop and go on.
- Trimming in the app on the posed path. The links are the kernel's own:
  the Lift and the radial relink.

**What it costs to change later.**

- The reach pad (0.2 mm step + 0.02 mm) is one constant in
  `rotary_keepout`.
- After #7328 merges, Rotary Parallel's wrap path (a part that is not a
  shape of revolution) is still proved by `protect_path`. It does not trim
  yet, so a wrap pass that meets an item is refused by name, never posted.
  Slice 2 can pass the keep-out to the wrap kernel.
- Owed follow-up, for whichever of #7493 and #7328 merges second: a named
  refusal on the wrap branch when the avoid list is not empty ("'Do not
  touch' is not read yet on a part that is not a shape of revolution"),
  with a pin.
- The entries live in `multiaxis::rotary_avoid`, so `rotary.rs` and
  `rotary_guided.rs` keep their size (the 400-line rule).
