## #17 - Thin-wall, thin-island, and open-bay adaptive roughing

**What was decided**

1. **Dedicated modular thin-wall adaptive planner (`crates/motion/src/machining2d/adaptive/thin/`)**:
   When an open-side adaptive level (2D `PassStart::Auto` / `PassStart::Outside` or 3D open-side roughing) contains thin protected features (ribs, narrow islands, tall webs, attached peninsulas) or open concave bays/channels, `pocket_hsm::hsm_passes` runs `plan_thin_aware` at the level scope so opposing sides of thin features stay balanced in lockstep:
   - Exterior conformal wall-offset spirals (`part.offset(r + d_k)`) shrink symmetrically toward thin features while keeping full wall backing.
   - Open concave bays and narrow channels enter monotonically from open mouths using bi-directional non-crossing trochoidal front arcs (`trochoid::front_arcs`) and reserve backing (`>= max(1.8 * thr, 2 * w)`) across thin ribs separating channels.
   - A prospective `WallMap` (2D EDT + pruned Zhang-Suen medial ridge, wrap angle, and wall-attachment monitor) checks standing stock and reserves diameter-supported half-moon support caps when needed, declining explicitly if an unbacked thin remnant still remains at the end of planning.
   - Each pass near a thin feature scales its cutting feed using both policy `cut_scales` and measured pass engagement (`section_feed_scale`), bounded in `[0.5, 1.0]`.
2. **Explicit `ThinOutcome` & cheap O(V) complexity pre-screen**:
   - `plan_thin_aware` returns `ThinOutcome::{NotApplicable, Planned, Declined(String)}`. Thick simple parts return `NotApplicable` and fall straight through to CamCraft's existing adaptive planner byte-for-byte with no extra notes.
   - Heavily-faceted or huge slices (`part_verts > 1_200` or estimated grid cells `> 2_500_000`) decline in `< 5 ms` before rasterizing, and every decline or post-check refusal surfaces an explicit `"adaptive: thin-wall plan declined (...) - standard adaptive used"` note (never a silent fallback).
3. **2D production wiring without perturbing non-thin `PassStart::Auto`**:
   - `generate.rs` supplies `side.stock` whenever `rest.is_none()`, `ring_side::resolve` preserves `side.stock` for `PocketStrategy::Adaptive`, and `pocket_hsm_start` threads `thin_stock` separately from `air_stock` so `PassStart::Auto` engages thin-wall awareness while keeping `air_stock = None` (and `stock_footprint = None` in `pocket.rs` whenever thin-wall does not engage).
   - Accepted thin-wall plans preserve `EntryRoom` (slot 4) and skip when an explicit pre-drilled hole seat (`seat.is_some()`) is requested.
4. **Cantilever stiffness policy status**:
   - `ThinWallPolicy::with_stiffness` computes Euler-Bernoulli cantilever compliance and recommends Z height bands (`recommended_band_mm`), exercised by unit tests and ready for material-modulus plumbing; production `PocketParams` currently invokes `ThinWallPolicy::default()` (geometry-only) until material stiffness is threaded into `PocketParams`.

**Why**

CamCraft's existing inward-first air-side adaptive planner clears one side of a thin rib or island before the other and peels off thin standing walls or peninsulas on the last cuts, or falls back to `OffsetRings` on open bays and tall narrow islands. Running conformal wall-offset spirals and open-mouth trochoidal channels at level scope eliminates peel events and reduces air travel while preserving CamCraft's contact-angle load bound, crossing-free invariant, and `golden_cl` determinism.

**What was considered and dropped**

- **Post-processing plain adaptive passes**: Re-ordering passes after generation cannot prevent one-sided thinning or isolated wrap singularities inside a single growth spiral; the geometry must be planned conformally from the start.
- **Unbounded thin-wall planning on every faceted STEP slice**: Running full-resolution raster + offset sweeps on 3,000+ vertex / 4.5M-cell slices caused multi-minute overhead before declining; the cheap O(V) pre-screen plus weighted work cap bounds worst-case overhead to milliseconds.
- **Unconditional `stock_footprint` on 2D `PassStart::Auto`**: Setting `stock_footprint` even when thin-wall does not engage would alter air-entry behavior on existing non-thin 2D Adaptive golden tests; gating it on `thin_engaged` keeps non-thin `PassStart::Auto` byte-for-byte identical.

**Cost to change later**

- Threading material modulus/force/deflection limits from `PocketParams` into `ThinWallPolicy::with_stiffness` is a localized wiring change in `pocket_hsm::hsm_passes` (the compliance and Z-band advisory math is already live).
- Tuning the O(V) pre-screen budgets (`MAX_PART_VERTS`, `MAX_EST_CELLS`) or extending thin-wall planning to pre-drilled interior pockets requires editing only `adaptive/thin/plan.rs` and `pocket_hsm.rs`.

**Provenance**

Clean-room public computational geometry (Held 1991; Felzenszwalb & Huttenlocher 2012; Zhang & Suen 1984; Stori & Wright 2000; Otkur & Lazoglu 2007; Held & Spielberger 2009; Timoshenko & Woinowsky-Krieger cantilever compliance) combined with our own 185-degree wrap / half-moon support-cap rules ported from our earlier open-source prototype. No vendor material consulted.
