## #7046 - A catalog case posts one program, opened or regenerated

**What was decided.**
1. `examples/catalog/2d/adaptive-pocket/adaptive-pocket.camproj` is
   written again with `cargo xtask catalog --rebuild`. Only the saved
   cache of "Adaptive rough" (`cache_gz`) changes: every coordinate is now
   exact (the shortest decimal that reads back to the same double). The
   stamps and the committed `adaptive-pocket.nc` do not change.
2. Two pins in `crates/app/tests/example_catalog/opened.rs` run
   `camcraft-cli process` on a case as committed and compare its program
   with the committed `.nc`: `adaptive_pocket_posts_its_program_as_opened`
   for this case, and `every_catalog_case_posts_its_program_as_opened`
   for every case that does not expect a refusal.

**Why.**
- The issue reported eight lines 0.001 mm off on macOS arm64. The same
  eight lines come out on x86_64 Linux (debug and release) from
  `camcraft-cli process`, while the heavy test
  `catalog_2d_adaptive_pocket::regenerates` passes on the same tree. The
  cause is the path, not the platform.
- `process` regenerates only an operation whose stamp is not current
  (`script/generate.rs`); the others post from the cache saved in the
  project. The adaptive-pocket cache was written in 62e0f70ec on a branch
  that did not yet hold the exact save of #5790 (ed27de6a5), so its
  values are snapped to 1e-6 mm. Three points are exact posting ties
  there (-2.7795, 0.1645, 22.0895). The post rounds a tie away from zero
  (`cnc.rs` `milli_units`), while the generated value is just under the
  tie: Y-2.78 for Y-2.779, X0.165 for X0.164, X22.09 for X22.089, and the
  arc after it I-1.986 for I-1.985. Each point is cut on two levels:
  eight lines.
- The generator output did not change, so the #3704 rule at the salt
  owes no `GENERATOR_OUTPUT_VERSION` bump.
- The regenerated program is the reference: it is what the generator
  computes; the saved cache is a 1 nm copy of it.

**Considered and dropped.**
- Platform-independent trigonometry in the 2D Adaptive planner (the
  #4604 way): the x86 run shows the same drift, so it would fix nothing.
- Refreshing `adaptive-pocket.nc` from the CLI output: it would make the
  committed program follow a stale-format cache, and `regenerates` would
  go red.
- Reading a snapped cache as stale on open: it would make every project
  that an earlier version saved regenerate. #5790 kept those values on
  purpose ("a file that an earlier version wrote keeps its snapped
  values"); a change of that law is the maintainer's.
- Loosening the catalog comparison: never.

- Rebuilding every catalog project: `cargo xtask catalog --rebuild` on
  this head rewrote 12 projects. Besides exact caches it adds fields that
  the writer learned since (`g_code_system`, `skipped`, `level`) and moves
  one stamp of `contour-tabs` (its `bottom_z` parameter is now written
  exact). None of those cases posts another program as opened (the
  `every_catalog_case` pin), so that churn is left to the next catalog
  rebuild.
- A check that a saved cache is on the 1e-6 mm lattice: the 2D generators
  that go through the clipper2 bridge make paths on that lattice, so the
  check also convicts exact caches (seven operations after the rebuild).

**Cost to change later.** Data only (one rebuilt `.camproj`) and the two
pins in `opened.rs`. Other committed projects (outside the catalog, for
example the guide projects in `examples/`) can still carry caches of the
snapping writer; the pins do not read them.
