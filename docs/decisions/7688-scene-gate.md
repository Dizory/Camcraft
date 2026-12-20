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

**The second gate run: one pin, and one clippy error.** One test failed -
`tests/orbit_frame_cost.rs::pan_and_zoom_frames_upload_no_document`, at
`zoom: the grid moved, so the overlay is uploaded every frame`, left 7 right 8.
The test was wrong, not the code, and `doc_uploads == 0` and `doc_walks == 0` -
the fix itself - held in the same run. The grid's step is
`nice_step(cam.dist / 10)` (`crates/ui/src/interact.rs`), quantized to the 1-2-5
decades, and `Camera::zoom` multiplies `dist` by `(1 - wheel * 0.1).clamp(0.5, 2.0)`
(`crates/ui/src/viewport/camera.rs`) - 2.0 for the -10 wheel step the test uses.
Doubling a quantized value does not always cross a bucket: a mantissa in
`(2, 2.5]` maps to the same `5 * decade` before and after the doubling (2.4 ->
5, 4.8 -> 5), and `dist` is clamped at 100 000, past which the grid is frozen
whatever the wheel does. One of the eight zoom steps therefore left the grid
bit-identical, and that frame legitimately uploaded nothing. The pin asked
`ovl_uploads == N`, so it asserted a property of `nice_step`, not of the gate.

**Chosen: keep the mixed zoom and pin what must be true** (the second way the
red step offered), rather than reshaping the zoom so every frame crosses a
bucket. To make `ovl_uploads == N` true by construction the test would have to
pin `cam.dist` to a value chosen for the doubling sequence, or step the wheel
unevenly so each frame jumps a bucket - and the first measures a camera the
harness never built, while both keep a pin that goes red again on any change to
the fitted distance, to `GRID_HALF_STEPS`, or to `nice_step`, for a reason that
is not a gate's law. What the gate must do on a camera move is this, and it is
now what the assertions name: the document is uploaded **zero** times and walked
**zero** times; no path line is built; the overlay is uploaded at least once
(the grid still follows the camera - the picture must not freeze) and never more
than once a frame; and `ovl_walks` is one per upload, "and no more", replacing
the old `== N`.

Nothing was weakened. The document half is unchanged and still zero, and the pan
half still pins `ovl_uploads == N` as its own assertion - a pan shifts
`cam.target`, the point the grid is centred on, so the grid's vertices move on
every frame and N is a law there, unlike the zoom's count. The sibling pin
`scene_gate_tests::a_pan_or_a_zoom_uploads_the_overlay_alone` was left green and
unweakened: its four `zoom(-10.0)` frames do cross a bucket at the seed's
distance (`Camera::default` is `dist: 80.0`, so `nice_step(dist / 10)` goes 10,
20, 50, 100, 200 - derived from the code, not remeasured). By the arithmetic
above that holds for the distance a test starts from, not in general, so its
comment now records the quantization and points at the honest bound in
`orbit_frame_cost.rs`; if it ever goes red the cause is this, and the fix is the
same bound, not the gate.

**Clippy.** `clippy::type_complexity` on
`let moves: [(&str, fn(&mut State)); 2]` in `scene_gate_tests.rs`: the pair is
now the named alias `type CamMove = (&'static str, fn(&mut State))`, which clippy
does not lint. The array, its contents and its loop are unchanged in meaning.

**The last clippy error: `Scene::digest` is test-only.** `cargo clippy -p
camcraft-ui --all-targets -- -D warnings` reported `method 'digest' is never
used` on the lib. The split above took the whole-scene chain's last live caller
- `sync_scene` now reads `digest_document` and `digest_overlay` - and left it
compiled for one reader, `overlay_parts_tests::the_parts_digest_is_the_flat_digest`.

**Chosen: (a) `#[cfg(test)]` on `Scene::digest`.** Every remaining caller is
already inside a `#[cfg(test)]` module of this crate (`overlay_parts_tests`,
`scene_gate_tests`, `tests/frame_cost_probe`, `tests/orbit_frame_cost`,
`path_overlay_tests`), and no crate outside `crates/ui` calls it, so the item
exists exactly where it is read. (b) - delete it and compare the halves against
`digest_document`/`digest_overlay` in the test - cannot hold the same property:
a `u64` per half says nothing about the chain that produced the flat value,
whose whole content is *the document's walk then the overlay's, in that order*.
Compared separately, each half would be pinned against its own flat
reimplementation and the order would only be re-stated, not checked. So the
test, its helper `flat_digest` and the #2653 pin are untouched: the split
digests, chained in that same order, still equal the flat digest. No
`#[allow(dead_code)]` anywhere - the item is `#[cfg(test)]`, so the lint has
nothing to say about the lib build.

**Cost to change later.** The chain is built in test builds only; the shipped
path computes the two halves and never their sum. If a live caller ever wants
one number again, drop the `#[cfg(test)]` - the body is unchanged and its value
is still the pre-#7688 flat digest.
