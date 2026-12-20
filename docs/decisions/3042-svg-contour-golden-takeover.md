## #3042 - SVG plate 2D Contour golden: which post it names, and where it lives (takeover of #6817)

**Decided (post):** the test keeps the default machine's mounted post
(`posting::post_setup`, built-in entry 0, Fanuc) and now names that post:
the module header, the test name
(`svg_plate_with_hole_contour_posts_golden_fanuc_program`), the post message
and the golden path. The golden is
`crates/app/tests/golden/nc/contour_svg_plate_with_hole.nc`, beside the other
Fanuc goldens at `golden/nc/` (dialect goldens nest under
`golden/nc/<dialect>/`).

**Why:** the review of #6817 found that the test said `linuxcnc.cps` while it
posted with Fanuc. Renaming makes the pin say what it runs with no change to
the program. `post_setup` is also the path a user takes (post with the
mounted post), so the pin covers that wiring as well. The posted bytes were
already Fanuc, so this choice needed no second regeneration for a different
dialect.

**Dropped:** selecting LinuxCNC explicitly (`posting::post_script` with
`assets/posts/linuxcnc.cps`). It would also be correct, but a LinuxCNC golden
of the hand-built plate with hole exists already
(`golden/nc/linuxcnc/contour_plate_with_hole.nc`), and this would skip the
mounted-post path.

**Decided (suite):** the test moved from its own top-level binary
(`tests/contour_svg_golden.rs`) into the existing `contour_dxf_sketch` suite as
`contour_dxf_sketch/svg_contour_golden.rs`. It reuses the suite's `TOOL`,
`tmp_dir`, `run` and `stock_contour_params` (the same Contour parameters the
PR set by hand), and the suite root now declares `mod common;` for
`common::write_golden`.

**Why:** the suite is the one for a 2D Contour on an imported sketch, which is
what this test does (an SVG import lands as the same sketch entity as a DXF).
A new top-level binary costs a link of about 100 MB
(`docs/process/testing.md`).

**Dropped:** the `mcp` suite with `mcp/svg.rs`: it tests the MCP and script
surfaces of the import, while this test drives the commands and the post.

**Cost to change later:** low; the module can move to another suite with its
golden unchanged.
