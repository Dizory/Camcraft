## #7170 - A flat STEP face that is not on an axis is one face to pick

- **Decided:** the face split joins the fragments of one smooth patch again
  when each corner, as it was before the weld, is 2e-6 mm or less from one
  plane (`crates/geometry/src/geometry/feature/near_flat.rs`). It grows from
  the largest fragment and tests against the plane of the whole group. A
  fragment that nothing joins keeps its exact plane and its face id. The id
  of a joined face has its boundary corners and its area, and no plane.
- **Why:** the face rule compared exact lattice planes, and the weld moves
  each corner by up to half a lattice step (1e-6 mm) on each axis. On the
  reporter's model, three flats became 22, 23 and 38 pick faces. The corners
  before the weld were 3.1e-13 mm or less from the STEP plane, and 5.6e-7 mm
  or less after it. The issue reports 1.6e-6 mm, so the bound is 2e-6 mm. The
  pinned bend of 0.001 mm is 500 times larger and stays two faces. The rule
  uses the mesh only, so it also works for a project that is opened again
  and for a model with no B-rep table.
- **Dropped:** to wait for the B-rep picks of #4639 (the pick is wrong
  now); the bound of half a lattice cell on the welded corners (a plane from
  a small welded fragment leans too much over a long flat); a coarser weld
  (it would change each face id and each edge id); a join of pick keys only (a
  flat would stay a patch of fragments, with no plane).
- **Effect on saved picks:** a pick of one fragment of such a flat has no
  match now. The two flat halves of one strip of a curved wall can also
  join, so the id of such a strip changes. A tangent band keeps its id when
  its boundary stays the same. It does not stay the same for a band that had
  false two-point rings from pinched fragments: the join removes rings of
  that type, and the band gets a new id.
- **Cost to change later:** small for the bound (one constant). A change of
  the id rule makes the saved picks of joined flats stale.
