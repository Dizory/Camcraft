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
