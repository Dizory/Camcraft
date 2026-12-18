## #ISSUE - 2D Contour: a Limit boundary cuts a closed outline only inside it

**What was decided.** A third extra-boundary mode, `Limit`, beside Include
and Exclude, for 2D Contour only. It shapes no area. After the area law,
each ring the Contour would ride is clipped to the Limit
(`Region::clip_ring`): a ring wholly inside stays a closed ring, a ring
wholly outside is not cut, and a ring the Limit crosses is cut open there.
Each kept stretch joins the selection's open runs, and the existing open-run
pass cuts it (`contour_open_run` on a part, `contour_open_run_sided`
otherwise): on the air side, one radius plus the stock to leave off it, the
leads past both ends, and the gouge refusal at every level. Picked open runs
are trimmed to the Limit too. A Limit round the whole outline returns the
region unchanged, so the closed-ring path is identical.

**Why.** The case is a plate wider than the machine's travel, cut in two
setups turned 180 degrees: each setup must finish only its part of the
outline, past the joint by an overlap. CamCraft already cuts open chains
(an open boundary from picks, open sketch chains with Left/Right, open runs
in a selection), but each needs the chain itself as the input. A part's
outline is one closed ring whose edges cross the joint, so no pick can stop
at the joint. Confining the ring to a region turns it into the open runs the
contour already cuts, so no new toolpath law was written: the side, the
offset, the leads, the level ladder and the gouge check are the open run's.

**Considered and dropped.**
- Exclude on a Contour: it shapes the ring the contour rides, so the ring
  would ride the joint line across the part.
- A new open-chain Contour: it exists (open boundary, open sketch chains);
  the gap was a ring stopped at a region, not an open chain.
- Clipping the finished closed-ring path: its entries, links and leads would
  be cut through. Clipping the ring before the cut keeps every law.
- A Limit on the whole-model, sketch and open-boundary arms: refused by name
  for now. The whole-model arm cuts by depth bands with its own ladder, and
  a sketch Contour can draw its chain to the extent wanted.
- A ring kept whole inside a ring cut open (a hole whose outline is cut
  open): refused by name, since alone it would read as an outline and the
  contour would stand on its other side.

**Cost to change later.** The mode is one enum word in the project file
(`limit`); Include and Exclude keep their stamp bytes. Extending the Limit
to the whole-model arm means clipping each depth band's rings the same way.
