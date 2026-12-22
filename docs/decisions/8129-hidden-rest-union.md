## #8129 - The hidden-rest scan reads overlapping bodies as their union

**Decided:** the hidden-rest scan of a finish (`stock_sim::scan_hidden_rows`)
reads each column as the union of the bodies that cross it, by a winding
count of the facet orientations (`sim::solid_union`). A facet met on its
edge or vertex counts by the angle it covers around the column. The count
is used only when the whole part mesh agrees on one orientation: each
edge is used as often in one direction as in the other (exact vertices).
Every facet turned inward gives the same union. A mesh that fails the edge
check, and a column whose count changes sign or does not return to zero,
keep the parity pairing of `solid_rest`, as before.

**Why:** parity pairs the crossings odd/even. Where two bodies overlap (a
solid inside a solid, two coincident solids) a gap between two pairs is
solid part, and verify named it as hidden stock that another setup or an
undercut cutter must cut. On main `137b58d5` a slab 0..10 with a body 2..6
inside it read 7.996 mm of hidden rest under a raster on its top; three
bodies 0..4, 0..4 and 4..6 read 6.003 mm. Both now read the single slab's
0.054 mm. The edge check is needed because one column cannot tell a body
inside a body from a bore whose facets face the wrong way: the cross-bore
fixture of #7588 has such a bore, and a column-only count read it as solid
(a false clean, the worse error).

**Dropped:**
- A column-only winding count (no edge check): it turns a wrongly wound
  cavity into solid and hides real rest.
- "Name no cavity in a column where bodies overlap": it needs the same
  orientation to find the overlap, and loses the rest under a real roof
  in that column.
- The same change in `solid_rest::crossings_from_claims` itself: that
  function also serves the stock thickness (`scan_hidden_stock`), the
  solid scan (`scan_hidden_solid`) and law (c) of `solid_rest`
  (orientation-free). The finding names only the hidden-rest advisory.

**Not changed:** a mesh with T-junctions, open edges or mixed orientation
keeps the parity reading and its old false reading where its bodies
overlap. No toolpath, gouge check or post changes.

**Cost to change later:** one call in `scan_hidden_rows.rs`, the
`oriented` field of its frame, and the new module.
