## #7688 - Two scene identities: a camera move uploads the overlay, never the document

**What was decided.** The viewport's upload gate (crates/ui/src/egui_app/scene_gate.rs)
now holds two identities instead of one, one for each half of the frame's scene:

- the DOCUMENT identity (`Identity::document`, `document_identity`) feeds
  `View3D::set_document` and `View3D::set_shade`. It reads the parts (their
  selection/stock/fill flags, vertex lists, deviation classes, source faces)
  and the shade buffers. No camera input reaches any of them.
- the OVERLAY identity (`Identity::overlay`, `overlay_identity`) feeds
  `View3D::set_overlay`, `set_arrows` and `set_marks`. It reads the overlay
  lines, the arrows and the marks - including the Z=0 ground grid, which is
  centred on the camera target and stepped by `dist / 10` (`interact::
  ground_grid_lines`, `nice_step`).

`SceneGate::changed` answers a `Changed { document, overlay }` and
`view_pass::sync_scene` uploads each half only when its own flag is set. The
content-digest fallback is split to match (`Scene::digest_document`,
`Scene::digest_overlay`; `Scene::digest` is still the one chain over both, in
the same order, so its value and the #2653 flat-digest pin are unchanged).
The shared-allocation rule of #5933 is kept on both halves: a cache's list is
held as one entry and never walked; only a producer's own list (the grid among
them) is fed by its floats, and only within the half it belongs to.

**Why.** The report measured ~102% of one CPU core panning or zooming the 3D
view with the GPU at 6-15%, and 9-41% with the Display menu's Grid off;
orbiting is smooth. Orbit writes only `cam.yaw`/`cam.pitch`, so one identity
for the whole scene stayed bit-identical and no upload happened. Pan writes
`cam.target` and zoom writes `cam.dist`, both of which move the ground grid, so
the single identity changed on every such frame and `sync_scene` re-ran all
five uploads - and `set_document` runs `feature_edges` over every triangle of
every part (`crates/ui/src/viewport/upload.rs`), which is the pegged core. The
grid is camera-dependent by design ("the floor under the bodies", #2172); the
document is not. Splitting the gate keeps the cost where the change is.

The overlay still refreshes: it is not excluded from the gate, it has its own.
A pan or a zoom frame sets `overlay`, so the drawn grid follows the camera
every frame. Excluding the overlay from the gate - or gating only the document
- would have frozen the grid, and `a_pan_or_a_zoom_uploads_the_overlay_alone`
(`scene_gate_tests.rs`), `pan_and_zoom_frames_upload_no_document` and
`a_still_frame_keeps_the_grid_and_a_part_change_still_uploads`
(`tests/orbit_frame_cost.rs`) pin both directions with counters, never times.

**Dropped.** (1) Leaving the overlay out of the gate to save the upload: the
grid would stop moving under the camera. (2) A second GPU buffer for the grid
alone, so a pan frame would write only the grid's vertices instead of the whole
overlay: it changes `View3D`'s buffers, the draw order and the overlay's
vertex budget (`MAX_OVERLAY_VERTICES`, where the grid deliberately goes first),
for a cost that is one flat copy of floats - the expensive walk was the
document's, and that is gone. (3) Gating the overlay by its digest on every
frame (the pre-#5933 law): a pan frame would walk every path vertex, which is
the traffic #5933 removed. (4) Touching `ground_grid_lines` so the grid would
stop depending on the camera: it is what makes the floor read at any zoom.

**Cost to change later.** Local to `crates/ui/src/egui_app/`: the gate, its two
tests and `view_pass::sync_scene`; the shells (`shell_window`, `shell_web`)
only pass the gate through, and their start-up uploads stay unconditional. The
accepted risk: a frame that moves the grid still re-uploads the whole overlay
buffer - the grid plus every shown path, arrows and marks - so panning a
document with many paths writes that buffer each frame. It is a flat copy of
already-built floats, not a rebuild, and it is the price of not freezing the
grid; if it ever shows up in the frame probe above 10 ms, option (2) is the
next step, and it is a viewport-local change.

**The red gate's four tests.** The first gate run on this change (12 steps, one
red: `ui suites: lib`) failed exactly four tests. Three are the pins this change
wrote, and their expectations were stale or mis-based - the tests changed, not
the code. The fourth is the pre-existing #7432 import test. That no upload went
the wrong way is pinned by the tests that stayed green in the same run:
`a_pan_or_a_zoom_uploads_the_overlay_alone`,
`a_still_frame_keeps_the_grid_and_a_part_change_still_uploads` (in both files),
`orbit_frames_walk_no_vertex_and_upload_nothing`,
`a_fresh_copy_of_the_same_scene_uploads_nothing` and
`the_gate_holds_the_lists_it_saw`. Each of the four is recorded here as the
test it touches:

1. `scene_gate_tests::each_changed_input_uploads_once` - **the test, updated;
   the new behaviour is correct.** The seed's Contour is selected, so
   `region_plane::shown_regions` gives it a translucent cut-region fill, and
   that fill is a *document* part (`world::collect_parts` pushes it with
   `fill: true`). Hiding the path, showing it again, clearing the selection and
   selecting it again therefore take that fill in and out of the scene: the
   overlay moves (the path lines) *and* the document moves (the fill). Under the
   one identity of #5933 that was one walk and one upload, which is what the
   expectations encoded; with two identities it is one walk and one upload of
   each half. The five steps now pin `(document, overlay) = (true, true)` and
   one walk per half; "a new path", "show all off/on", "palette" and "theme"
   still pin the overlay alone (`(false, true)`, overlay walk only). The pin is
   stronger than a boolean: each half's answer and each half's walk count is
   named. The theme step keeps `uploads: None` - the theme's reach over the
   document is the content digest's to judge, and `Frames::frame` checks that
   answer against the digest on every frame - but its walk count is now pinned
   too (overlay only: the ground ink and the path colours are overlay floats,
   and no document float takes a theme).
2. `tests/orbit_frame_cost.rs::pan_and_zoom_frames_upload_no_document` and
   `::orbit_frames_with_many_paths_name_their_costs` - **the test, updated; the
   counters were mis-based.** `Motion`'s `doc_walks`/`ovl_walks` read the
   gate's cumulative counters at the end, but `motion()` warms the gate with one
   `changed` call before the measured frames, and a fresh gate has seen nothing,
   so that warm-up frame walks both halves. The pin `doc_walks == 0` was
   therefore always off by one, and `ovl_walks == N` by one. The warm-up's
   baseline is now subtracted, so the assertions judge exactly the N measured
   frames and their strength is unchanged. No assertion was weakened.
3. `hidden_poll_tests::a_hidden_import_ends_without_a_frame` - **the test,
   updated; not on the gate's path.** Nothing in this change is reachable from
   `hidden_poll::wake` / `State::poll_workers`. Its failure is its timing
   premise: `timed >= 1` needs a worker still busy at the first wake, and the
   12-facet STL of the fixture can land between `run` and that wake - the window
   is a few microseconds against a few hundred, which a lib suite running with
   this change's extra heavy frame test can lose. The premise is now
   deterministic: a second import is queued behind the first, so a worker is
   busy at the first wake however fast the file lands, and the pin also records
   that a hidden wake starts the queue (`hidden_poll.rs`'s own words: "landing a
   result and starting the next round or queued job"). The assertions were not
   weakened - both imports must land, and the timer must have run and then
   stopped. This is the one of the four whose failure was not read from the
   gate's own log, so it is the one to re-check first if the step stays red.
