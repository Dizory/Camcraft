## #7882 - 2D Contour: stated tab positions (slice 1)

**What was decided.**

- A 2D Contour can state where each tab stands: `PathPicks::tabs`, a list of model-XY points beside the start and exit picks. Empty is the tab count's even spacing, as before. With positions stated, the tab count must be the number of positions (`contour_tab_at::door`, refused by name at the command door and in `ContourParams::validate`). So every guard that reads `tab_count > 0` (the tab-top level, the tab hop, the exit-pick refusal, the compensation refusals, the finish-sequence refusal) holds for stated tabs unchanged.
- Each position belongs to the closed ring of its band nearest it, within the start pick's reach (1.5 tool diameters plus the stock to leave of the cutter-centre ring, `contour_start_reach::reach`). One tab is centred on the position's projection onto that ring (`contour_tab_at::assign`).
- The tab is fitted by the count law's own rounds (`tab_bridge::grow`, split out of `fit_tabs` with the same arithmetic): the window starts at the tab width plus the tool diameter and grows evenly on both sides until the bridge holds at a corner or past a lead. The centre stays on the position; the tab is never moved.
- A position the law cannot hold is refused by name before any band is emitted (`contour_tab_at::check`, called from `contour_region::emit_planned` and from `WholePlan::emit_with` / `flush`): off every ring ("tab 2 at (x, y) is d mm from the nearest cutter path, farther than ..."), two tabs closer than one window ("... overlap"), a tab longer than its ring, a bridge that never fits, a tab another cut of the level cuts into or frees (the `tab_clear` and `tab_band` holds), two tabs that grow into one, a ring not cut under the tab top. Nothing is moved, dropped or held silently.
- A ring with no stated position is cut through at every level, with a note ("no tab position is stated on the loop through (x, y); it is cut through").
- The whole-model contour (all depth bands at once, so a position is off the chain only when it is off every band) and the picked-ring and region contours take stated tabs. Refused by name in slice 1: a start point beside stated tabs, a tilted (3+2) contour, a DXF sketch source, open runs (`walk_open_chain`, and so also a pick of rings and runs together), and 'Do not touch' items. Every other kind refuses a tab position at its door (`operation::pick_tabs`).
- Stored in the project file as `picks.tabs: [[x, y], ...]`, written only when not empty. Staleness: the op stamp digests the positions after the start and exit picks, nothing when empty (`params/digest.rs`). A turned work offset turns the positions with the start and exit picks (`wcs_yaw_params`). MCP takes them through the `picks` object of `add_operation` / `edit_operation`.

**Why points, not distances along the chain.** The arc-length parameter of a ring is not stable: its seat moves with the start pick, the axis start, a compensation seam and the lead room; its direction follows climb and side; and its length changes with the stock to leave and the tool. A distance typed today would name another place after any of those changes. A model point names the same wall whatever the tool, the side or the direction, it is how the start and exit picks and the sheet profiles' manual tabs (`SheetTabs::at`, #5319) already state a place on a contour, and the viewport can pick it the same way in slice 2.

**Why in `PathPicks`.** The positions ride the one pick list every kind already carries (`OpParams::path_picks`, `ContourParams::picks`), its file object and its MCP patch, so no new field enters the contour's parameter structs. The cost is one `tabs: Vec::new()` on each literal of `PathPicks` (same line, so no file over 400 lines grows). Dropped: a `tab_at` field on `ContourParams` and `OpParams::Contour` (about 190 files). Dropped for now: a third `PickRole`; the viewport slice adds it when it arms a tab pick.

**Why the count must equal the positions.** It is the sheet profiles' rule ("the tab count is N but M tab positions are stated"), and it keeps every `tab_count > 0` guard true for stated tabs without a second test beside each one.

**Why a start point is refused beside stated tabs.** The count law ends its windows on marks measured from the pick, so no window covers the seam and every tabbed level enters at the pick. A stated window can cover the seam; the tabbed levels would then enter after that tab, not at the pick. Splitting the cut at the seam makes two touching cuts that `tab_clear` reads as another cut into the tab (the same wall #7117 met). Refused until that split exists.

**Safety floor (what is not loosened).**

- Tab height, the tab-top level (#2579), the ride (#7117), the tab hop and the depth refusal (#5978) read `tab_count`, which a stated contour keeps at the number of positions.
- Control and wear compensation refuse tabs (`contour_comp`), and the finish sequence refuses tabs at generate: both refuse stated tabs the same way. #4309 (tabs and compensation across finish bands) is untouched.
- The bridge (`tab_bridge`), the other-cut law (`tab_clear`) and the band law (`tab_band`) run unchanged on stated windows; only the starting windows differ.
- A ring fitted outside a band fit (`fit_tabs` with positions, never reached) stands whole under the tab top rather than guess.

**Count mode unchanged.** With no position every new call is the old call: `fit_rings` maps `fit_tabs`, `fit_tabs` is `grow` from the same windows, `check` and `not_here` return at once, the DTO writes no `tabs` key and the stamp writes nothing. Pinned by the existing tab suites and goldens and by `no_stated_position_is_the_counted_path_byte_for_byte`; `stated_tabs_at_the_count_laws_own_places_cut_the_counted_path` shows the stated law reproduces the counted windows.

**Older builds.** `PathPicksDto` has no `deny_unknown_fields`: an older build ignores `picks.tabs` and lays the stated count evenly. The part is still held by that many tabs, not at the stated places.

**Slice 2 (not in this PR).** A `PickRole::Tab` with viewport picking snapped to the wall, a position list beside the tab count on the Contour page, DXF sketch sources (a check across every chain), 'Do not touch' (`contour_avoid_emit`), open runs beside rings, and a start point beside stated tabs (a seat split).

**Provenance.** Our own rule over the existing tab law: the closest point on a polyline and arc length along it (plane geometry), the start pick's reach (#1448). No vendor material consulted.
