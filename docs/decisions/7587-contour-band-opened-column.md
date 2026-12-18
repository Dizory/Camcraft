## #7587 - A later 2D Contour finish band goes down in an opened column

**Decided (unattended, issue worker).** On the bore side (`Side::Inside`)
with a helix entry, a later finish band (finishing or spring) no longer
flies an earlier band's helix again. Before it looks for a helix site, the
band looks for a site on a feed that an earlier band cut on the same level,
at most the half tool radius (`plunge_law::CORE`) from the band's own pass
start. The site must also meet these conditions:

- the column at the site is cleared (`plunge_law::column_cleared`);
- the link from the site to the pass start stays in the band's center
  (`chord_clears_on_lattice`);
- the link crosses no planned path of the band (`chord_hits_plan`), no
  earlier feed and no feed of the band (`seg_crosses_prior`, the verifier's
  crossing law).

Where a site proves out, the band rapids over it, feeds down from the
level's start plane (the column is open, so no plunge law runs on it), and
feeds out to its pass start at the lead-in feed. This is a short radial cut
onto the wall: the allowance of the earlier band (0.127 mm in the issue).
A pass start that lies on an earlier cut (a spring pass on the finishing
pass) is its own site and needs no link. One note names this entry for each
band. Where no site proves out (the first band, a band step wider than the
half radius, a link that crosses), the #7158 helix search runs as before.

**Pins of the site checks (review rework).** The site choice is a pure
function (`pick_site`), and unit pins in the module hold its two crossing
checks: a farther site whose link crosses an earlier band's feed, and one
whose link crosses a feed of the band itself, are refused (no site, so the
helix search runs). Each pin goes red when its check is removed. The
`column_cleared` check holds by construction (each site lies on a feed cut
at the level), so no input can make it refuse; it stays as the plunge law's
own proof of the column, and no pin can go red without it.

**Why.** The issue's expected result: the later band goes down in the
column that the first band opened and moves out to the pass start at
depth, and no band flies a helix that cuts nothing. Each other way to reach
a pass start outside the earlier band's ring at depth crosses that ring (a
`Crossing` that holds the post), so the #7158 orbit could only end in a
retract and a dive at the pass start, which takes the allowance with the
side of the tool over the full level depth.

**Considered and dropped.**
- A helix at the band's own pass start: its orbit crosses the earlier
  band's ring 0.127 mm inside it (the #7158 crossing).
- Naming the second dive as a stand-in dive in verify only: the dive stays,
  and the issue asks for it only where a plunge must stay.
- A rapid down to the plunge height over the level in the opened column:
  faster, but the column top is read the same way as every other descent of
  the level (`Lvl::mat_top`), so the feed from the start plane stays.
- The same way down for the ramp, arc and plunge arms: not asked by the
  issue; the helix arm only.

**Cost to change.** One module (`machining2d/contour_band_column.rs`) and
one call in `contour_bore.rs`. Remove the call to return to the #7158
behaviour. The pins of #7158 now expect one helix per level of the rough
band and one opened-column descent per level of each later band.
