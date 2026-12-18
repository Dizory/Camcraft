//! Thin-wall and thin-island-aware adaptive roughing planner.
//!
//! Clean-room conformal wall-offset + trochoidal corridor/channel engine:
//! 1. **Exterior conformal roughing (`part.offset(r + d_k)`)**: shrinks from the
//!    outermost uncut stock distance `d_max` down to `0.0` in equal steps
//!    `<= optimal_load * D`. Every rib, narrow island, and tall web is approached
//!    symmetrically from both sides at identical distance `d_k`, staying 100%
//!    wall-backed with convex corner radii `>= r + d_k` (zero corner spikes,
//!    zero side-imbalance, zero thin whiskers, zero retracts on closed spirals).
//! 2. **Narrow-channel & open-bay trochoidal entry (`trochoid::front_arcs`)**:
//!    - Narrow open channels (`mouth_w <= 2.3 * D`, e.g. 1.5*D slots) sweep
//!      monotonically from one open mouth with non-crossing crescent front arcs
//!      (parallel microlift returns -> 0 retract hops, 0 peels).
//!    - Wide open concave bays (`open-pocket`, `wide-slot`, `c-pocket`) first
//!      open a narrow centerline trochoidal corridor (`rho <= 0.5 * r`) from the
//!      open mouth into the bay interior, then expand outward via conformal
//!      wall-offset contours (`part.offset(r + d_k)`) straight into all enclosing
//!      walls (low Air/Cut, 0 peels, continuous/parallel links).
//! 3. **Order-study backing rule**: when a thin rib separates an open channel
//!    from a narrow closed-sides channel, the open side pauses at `>= 1.8 * thr`
//!    solid backing while the narrow channel clears, then finishes the backing
//!    side in one uninterrupted sweep.
//! 4. **Prospective `WallMap` + diameter-supported half-moon fallback** (`support_cap`),
//!    **rounded wall cleanup laps** (`wall::laps`), and **per-pass feed scaling**
//!    near thin features.
//!
//! Provenance: clean-room public computational geometry (Held 1991; Stori &
//! Wright 2000; Otkur & Lazoglu 2007; Held & Spielberger 2009; Euler-Bernoulli
//! cantilever beam compliance) and our own roughing rules. No vendor material
//! consulted.

use crate::cl::lattice;
use crate::geo2d::{Loop, Point2, Region};
use crate::load::{deg_at_rim, load_at_rim};
use crate::machining2d::GenError;
use crate::machining2d::pocket_hsm::{HSM_REST_MAX, components};
use crate::machining2d::slots::chord_clears;

use super::air_chain::split_runs;
use super::air_uncross::Kept;
use super::front::{densify, dist, len};
use super::lift;
use super::lift_link::{GRAZE, LIFTS, Leg, LinkLaw, RAMP_RUN, Return, crosses_any, free_map, legs};
use super::lift_split::Piece;
use super::lift_swept::Swept;
use super::loops;
use super::medial::Spine;
use super::raster::Raster;
use super::thin_wall::{
    SupportCap, ThinFeature, ThinWallPolicy, WallMap, detect_thin_features, support_cap,
};
use super::trochoid;
use super::wall;
use super::{AdaptivePlan, AdaptiveSpec, BITE_LOAD, GRID_PER_D, SPIRAL_STEPS, tidy};

/// Gap outside the stock edge for the first air-side plunge (mm).
const AIR_GAP: f64 = 0.005;

/// Cap on iterations per phase (Prime Directive: never hang).
const MAX_STEPS: usize = 600;

/// Minimum remaining stock area (in cells^2) worth planning another pass for.
const MIN_REM_CELLS: f64 = 16.0;

/// Deterministic upper cap on weighted trial/offset operations per level so
/// large, heavily-faceted real STEP slices never stall for minutes while
/// keeping full headroom for all thin-wall/open-bay geometries.
const MAX_WORK_OPS: usize = 6_000;

/// Stepover ladder (fractions of optimal width) for fallback fronts / corner easing.
const THIN_STEPS: [f64; 7] = [1.0, 0.85, 0.70, 0.55, 0.40, 0.25, 0.14];

/// Result of thin-wall-aware adaptive planning for one planar level.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct ThinPlan {
    pub plan: AdaptivePlan,
    pub worst: (f64, Point2),
    pub thin_features: usize,
    pub half_moons: usize,
    pub balanced_rounds: usize,
    pub recommended_band_mm: Option<f64>,
}

/// Shared mutable planning state across all stages.
struct State<'a> {
    center: &'a Region,
    part: &'a Region,
    s: AdaptiveSpec,
    height_mm: f64,
    policy: ThinWallPolicy,
    thin_feats: Vec<ThinFeature>,
    wall_map: WallMap,
    thr: f64,
    w: f64,
    seg: f64,
    rim: f64,
    bound: f64,
    bite: f64,
    read: (f64, f64, f64),
    ras: Raster,
    rem_mat: Region,
    kept: Kept,
    passes: Vec<Vec<Point2>>,
    feed_scales: Vec<f64>,
    tail: Option<usize>,
    worst: (f64, Point2),
    reserved_caps: Vec<SupportCap>,
    half_moons: usize,
    balanced_rounds: usize,
    work_ops: usize,
    poly_weight: usize,
    cell_weight: usize,
}

impl State<'_> {
    fn over_work(&self) -> bool {
        self.work_ops >= MAX_WORK_OPS
    }

    fn tick_work(&mut self, n: usize) -> bool {
        self.work_ops = self.work_ops.saturating_add(n);
        self.work_ops >= MAX_WORK_OPS
    }
    /// Active standing material minus any reserved half-moon support caps.
    fn active_mat(&self) -> Result<Region, GenError> {
        let mut m = self.rem_mat.clone();
        for cap in &self.reserved_caps {
            m = m.difference(&cap.shape)?;
        }
        Ok(m)
    }

    /// Update `rem_mat` by subtracting the cutter sweep of `pts`.
    fn erase_sweep(&mut self, pts: &[Point2]) -> Result<(), GenError> {
        if pts.len() < 2 {
            return Ok(());
        }
        let _ = self.tick_work(self.poly_weight * 2);
        let h = self.ras.h;
        let sw = Region::sweep(&[pts.to_vec()], self.s.r)?;
        self.rem_mat = tidy::tidy(&self.rem_mat.difference(&sw)?, 0.25 * h, 0.1 * h, 4.0 * h * h)?;
        Ok(())
    }

    /// Commit one pre-validated polyline `piece` onto `ras`, `rem_mat`, `kept`,
    /// and `passes`, optionally chaining in-plane onto `passes.last()` via a
    /// clear direct chord or `air_chain::link` retrace (0 hops, same stretch).
    /// All vertices are snapped to the `cl::lattice` grid so microlift return
    /// landings (`microlift::profile`) match retraced pass endpoints bit-for-bit.
    fn commit_piece(
        &mut self,
        piece: Vec<Point2>,
        f_scale: f64,
        chain_prev: bool,
        allow_retrace: bool,
    ) -> Result<bool, GenError> {
        if piece.len() < 2 {
            return Ok(false);
        }
        let d = 2.0 * self.s.r;
        let link_lim = (self.bound - 1.0).max(self.bite);
        if chain_prev
            && let Some(last) = self.passes.last()
            && let Some(&last_end) = last.last()
        {
            // 0. Exact coincidence (already connected at vertex), clear direct
            //    air chord, or in-plane retrace along the run just cut.
            let joint_opt: Option<Vec<Point2>> = if dist(last_end, piece[0]) <= 1e-4 {
                Some(Vec::new())
            } else if dist(last_end, piece[0]) <= 5.0 * d
                && let Some(ch) = super::air_chain::chord(
                    &self.ras,
                    &self.kept,
                    self.center,
                    last_end,
                    piece[0],
                    (self.s.r, self.rim, link_lim),
                )
            {
                let n = ch.len();
                Some(ch.into_iter().skip(1).take(n.saturating_sub(2)).collect())
            } else if allow_retrace
                && let Some(t) = self.tail
                && let Some(prev_run) = last.get(t..)
            {
                super::air_chain::link(
                    &self.ras,
                    &self.kept,
                    self.center,
                    prev_run,
                    piece[0],
                    (self.s.r, self.rim, link_lim),
                )
            } else {
                None
            };

            if let Some(joint) = joint_opt {
                let mut bridge = Vec::with_capacity(joint.len() + 2);
                bridge.push(last_end);
                bridge.extend_from_slice(&joint);
                bridge.push(piece[0]);
                let mut combined = bridge.clone();
                combined.extend_from_slice(&piece[1..]);
                if !self.kept.crosses_any(&bridge)
                    && !self.kept.crosses_any(&piece)
                    && super::first_crossing(std::slice::from_ref(&combined)).is_none()
                {
                    if self.tick_work(self.cell_weight) {
                        return Ok(false);
                    }
                    let mut b_trial = self.ras.clone();
                    let before = b_trial.standing();
                    let bwk = b_trial.walk_until(&combined, self.read, self.bound + 1e-9);
                    if bwk.0 <= self.bound + 1e-9 && before.saturating_sub(b_trial.standing()) >= 2 {
                        note_worst(&mut self.worst, bwk);
                        self.ras = b_trial;
                        self.kept.add(&bridge);
                        self.kept.add(&piece);
                        self.erase_sweep(&piece)?;
                        if let Some(last_mut) = self.passes.last_mut() {
                            let run_start = last_mut.len() + joint.len();
                            last_mut.extend(joint);
                            last_mut.extend(piece);
                            self.tail = Some(run_start);
                        }
                        if let Some(last_fs) = self.feed_scales.last_mut() {
                            *last_fs = last_fs.min(f_scale);
                        }
                        return Ok(true);
                    }
                }
            }
        }

        if self.kept.crosses_any(&piece) || super::first_crossing(std::slice::from_ref(&piece)).is_some() {
            return Ok(false);
        }
        if self.tick_work(self.cell_weight) {
            return Ok(false);
        }
        let mut p_trial = self.ras.clone();
        let before = p_trial.standing();
        let pwk = p_trial.walk_until(&piece, self.read, self.bound + 1e-9);
        if pwk.0 > self.bound + 1e-9 || before.saturating_sub(p_trial.standing()) < 2 {
            return Ok(false);
        }
        note_worst(&mut self.worst, pwk);
        self.ras = p_trial;
        self.erase_sweep(&piece)?;
        self.kept.add(&piece);
        self.passes.push(piece);
        self.feed_scales.push(f_scale);
        self.tail = Some(0);
        Ok(true)
    }

    /// Conformal wall-offset roughing (`part.offset(r + d_k)`) inside `domain`
    /// from outermost uncut distance `d_max` down to `stop_dist` (usually `0.0`,
    /// or `>= 1.8 * thr` to preserve backing on a thin rib until the opposite
    /// channel clears).
    ///
    /// - Whole closed rings strictly inside `domain` whose engagement holds
    ///   `self.bound` spiral continuously via `ramp_onto` (0 hops, 0 air,
    ///   perfectly balanced backing on both sides of any thin rib/island/web).
    /// - Partial rings clipped by `domain` or already-cleared space split into
    ///   clean open-air runs, chained in-plane (`chain_prev = true`) or linked
    ///   with parallel microlift returns (0 hops).
    fn run_conformal_offsets(
        &mut self,
        target_part: &Region,
        domain: &Region,
        stop_dist: f64,
        step_scale: f64,
        allow_closed_spiral: bool,
        morph_hull: bool,
    ) -> Result<usize, GenError> {
        self.run_conformal_offsets_from(target_part, domain, stop_dist, step_scale, allow_closed_spiral, morph_hull, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn run_conformal_offsets_from(
        &mut self,
        target_part: &Region,
        domain: &Region,
        stop_dist: f64,
        step_scale: f64,
        allow_closed_spiral: bool,
        morph_hull: bool,
        start_d_hint: Option<f64>,
    ) -> Result<usize, GenError> {
        let r = self.s.r;
        let d = 2.0 * r;
        let w_nom = (self.w * step_scale).max(0.25 * self.w);

        // Find the maximum offset distance `d_max` of `target_part` whose boundary
        // still bites uncut stock inside `domain`.
        let (lo, hi) = match self.rem_mat.bounds() {
            Some(b) => b,
            None => return Ok(0),
        };
        let max_probe = dist(lo, hi) + r;
        let mut d_max = 0.0f64;
        let probe_step = (0.75 * w_nom).max(0.3);
        let mut probe_d = stop_dist;
        while probe_d <= max_probe {
            if self.tick_work(self.poly_weight) {
                return Ok(0);
            }
            let off = target_part.offset(r + probe_d)?;
            let mut touches = false;
            for l in off.loops() {
                let ring = densify(l.points(), self.seg.max(0.5), true);
                if ring.iter().any(|&p| domain.contains(p) && !self.ras.disc_clear(p, r)) {
                    touches = true;
                    break;
                }
            }
            if touches {
                d_max = probe_d;
            } else if probe_d > d_max + 2.0 * r {
                break;
            }
            probe_d += probe_step;
        }
        if d_max <= stop_dist + 1e-4 {
            return Ok(0);
        }

        // Equal stepover `<= w_nom` from `d_max` down to `stop_dist`, with
        // adaptive closed-spiral step reduction (`1.0, 0.65, 0.42, 0.28`) when
        // a concave boss/web waist would otherwise spike > bound and shatter
        // the closed spiral into dozens of quadrant pieces!
        let span = d_max - stop_dist;
        let n_steps = (span / w_nom).ceil().max(1.0) as usize;
        let step_w = span / n_steps as f64;

        let mut committed = 0usize;
        let mut spiral: Vec<Point2> = Vec::new();
        let mut last_closed_ring: Option<Vec<Point2>> = None;
        let mut spiral_fs = 1.0f64;

        let flush_spiral = |st: &mut State<'_>,
                            spiral: &mut Vec<Point2>,
                            last_ring: &mut Option<Vec<Point2>>,
                            fs: f64|
         -> Result<usize, GenError> {
            let mut n = 0usize;
            if let Some(ring) = last_ring.take() {
                let at = nearest_idx(&ring, spiral.last().copied().unwrap_or(ring[0]));
                let close: Vec<Point2> = ring[at..].iter().chain(&ring[1..=at]).copied().collect();
                let mut walk_close = Vec::with_capacity(close.len() + 1);
                if let Some(&prev_end) = spiral.last() {
                    walk_close.push(prev_end);
                }
                walk_close.extend_from_slice(&close);
                let mut check = spiral.clone();
                check.extend_from_slice(&close);
                if !st.kept.crosses_any(&walk_close) && super::first_crossing(std::slice::from_ref(&check)).is_none() {
                    let mut trial = st.ras.clone();
                    let wk = trial.walk_until(&walk_close, st.read, st.bound + 1e-9);
                    if wk.0 <= st.bound + 1e-9 {
                        note_worst(&mut st.worst, wk);
                        st.ras = trial;
                        spiral.extend(close);
                    }
                }
            }
            if spiral.len() >= 2 {
                let path = std::mem::take(spiral);
                for piece in st.kept.split(&path) {
                    if piece.len() >= 2 {
                        st.erase_sweep(&piece)?;
                        st.kept.add(&piece);
                        st.passes.push(piece);
                        st.feed_scales.push(fs);
                        st.tail = Some(0);
                        n += 1;
                    }
                }
            }
            Ok(n)
        };

        // Pre-compute the previous run's centroid so open conformal rings stay
        // grouped on the same side instead of ping-ponging across a rib/island.
        let mut prev_run_mid: Option<Point2> = None;

        let part_is_convex = {
            let pts: Vec<Point2> = target_part.loops().iter().flat_map(|l| l.points().iter().copied()).collect();
            target_part.loops().len() == 1
                && Loop::convex_hull(&pts)
                    .ok()
                    .flatten()
                    .and_then(|h| Region::new(vec![h]).ok())
                    .is_some_and(|hull| (hull.area() - target_part.area()).abs() <= 1e-3 * hull.area().max(1.0))
        };

        let make_off = |dk: f64| -> Result<Region, GenError> {
            if part_is_convex {
                Ok(target_part.offset(r + dk)?)
            } else {
                // On non-convex exterior parts (`morph_hull = true`, e.g. `tall-web`),
                // shrink the morphological closing radius monotonically from a full
                // convex-hull-like `10 mm` at large `dk` down to `0.42 * r` at `0.05`.
                // Because closing is monotone in `(dk, fillet_r)`, every ring nests
                // strictly inside the previous ring (`0` crossings, `1` unbroken spiral!).
                // On open-bay interiors (`morph_hull = false`, e.g. `open-pocket`),
                // keep tight `0.20 * r` corner fillets so interior back corners clear <= 1%.
                let fillet_r = if morph_hull {
                    (2.2 * dk).clamp(0.42 * r, 10.0)
                } else {
                    (0.5 * r).min(0.20 * r + 0.5 * dk)
                };
                let off_smooth = target_part.offset(r + dk + fillet_r)?.offset(-fillet_r)?;
                if off_smooth.is_empty() { Ok(target_part.offset(r + dk)?) } else { Ok(off_smooth) }
            }
        };

        let mut cur_d = match start_d_hint {
            Some(sd) if sd > stop_dist + 1e-4 => sd + step_w,
            _ => d_max + step_w,
        };
        let target_d = stop_dist.max(0.008);
        for _iter in 0..(n_steps * 6 + 16) {
            crate::cancel::check_inner()?;
            if cur_d <= target_d + 1e-6 || self.tick_work(1) {
                break;
            }
            let dk_nom = (cur_d - step_w).max(target_d);
            let near_thin = dk_nom < (2.0 * self.thr).max(r);

            // Try extending a single continuous closed conformal spiral, stepping
            // down `frac` (`1.0 .. 0.12`) if any corner or boss/web waist needs
            // lighter radial engagement to stay unbroken all the way to `target_d`!
            if allow_closed_spiral {
                let fracs: &[f64] = &[1.0, 0.65, 0.42, 0.28, 0.18, 0.12];
                let mut closed_ok = false;
                let mut skipped_air_ring = false;
                for &frac in fracs {
                    if self.tick_work(self.poly_weight) {
                        break;
                    }
                    let dk = (cur_d - frac * step_w).max(target_d);
                    let off = make_off(dk)?;
                    if off.loops().len() != 1 {
                        break;
                    }
                    let ring = conformal_ring(&off.loops()[0], self.seg, self.s.climb);
                    if !ring.iter().all(|&p| domain.contains(p)) {
                        break;
                    }
                    let bites_any = ring.iter().any(|&p| !self.ras.disc_clear(p, r));
                    if !bites_any {
                        if !spiral.is_empty() {
                            cur_d = dk;
                            skipped_air_ring = true;
                            break;
                        }
                        continue;
                    }
                    let fs = pass_feed_scale(&ring, &self.thin_feats, self.height_mm, d, &self.policy);
                    let step_gap = (cur_d - dk).max(0.1 * step_w);
                    if self.tick_work(self.cell_weight) {
                        break;
                    }
                    let try_spiral_step = |st_ras: &Raster, sp: &[Point2], pre_close: Option<&[Point2]>| -> Option<(Vec<Point2>, Raster, (f64, Point2))> {
                        let mut trial = st_ras.clone();
                        let mut add = Vec::new();
                        let mut wk_max = (0.0f64, Point2::new(0.0, 0.0));
                        if let Some(prev_ring) = pre_close {
                            let at = nearest_idx(prev_ring, sp.last().copied().unwrap_or(prev_ring[0]));
                            let close: Vec<Point2> = prev_ring[at..].iter().chain(&prev_ring[1..=at]).copied().collect();
                            let mut w_close = Vec::with_capacity(close.len() + 1);
                            if let Some(&pe) = sp.last() {
                                w_close.push(pe);
                            }
                            w_close.extend_from_slice(&close);
                            if self.kept.crosses_any(&w_close) {
                                return None;
                            }
                            let wk = trial.walk_until(&w_close, self.read, self.bound + 1e-9);
                            if wk.0 > self.bound + 1e-9 {
                                return None;
                            }
                            note_worst(&mut wk_max, wk);
                            add.extend(close);
                        }
                        let from_opt = add.last().or_else(|| sp.last()).copied();
                        let ramp: Vec<Point2> = if let Some(fr) = from_opt {
                            ramp_onto(&ring, fr, step_gap, self.s.climb)
                        } else {
                            // Starting a fresh closed spiral: first check if `ring`
                            // itself already has an open-air vertex (`gap = 0`, zero
                            // outward overshoot outside `domain` or across kept wings!).
                            let m = if ring.len() > 2 && dist(ring[0], *ring.last().unwrap()) <= 1e-6 {
                                ring.len() - 1
                            } else {
                                ring.len()
                            };
                            let mut chosen: Option<Vec<Point2>> = None;
                            if let Some(si) = (0..m).find(|&i| trial.disc_clear(ring[i], r)) {
                                let cand: Vec<Point2> = (0..m).map(|j| ring[(si + j) % m]).collect();
                                if !self.kept.crosses_any(&cand) {
                                    chosen = Some(cand);
                                }
                            }
                            if let Some(c) = chosen {
                                c
                            } else {
                                let mut ramp_found: Option<Vec<Point2>> = None;
                                for &g in &[0.4 * step_gap, 0.8 * step_gap, step_gap + AIR_GAP] {
                                    let found_pt = ring
                                        .iter()
                                        .copied()
                                        .step_by((ring.len() / 24).max(1))
                                        .find(|&p| {
                                            let r_try = ramp_onto(&ring, p, g, self.s.climb);
                                            domain.contains(r_try[0])
                                                && trial.disc_clear(r_try[0], r)
                                                && !self.kept.crosses_any(&r_try)
                                        });
                                    if let Some(p) = found_pt {
                                        ramp_found = Some(ramp_onto(&ring, p, g, self.s.climb));
                                        break;
                                    }
                                }
                                ramp_found.unwrap_or_else(|| ramp_onto(&ring, ring[0], step_gap + AIR_GAP, self.s.climb))
                            }
                        };
                        let start_ok = from_opt.is_some()
                            || (domain.contains(ramp[0]) && trial.disc_clear(ramp[0], r));
                        let mut w_ramp = Vec::with_capacity(ramp.len() + 1);
                        if let Some(pe) = from_opt {
                            w_ramp.push(pe);
                        }
                        w_ramp.extend_from_slice(&ramp);
                        if !(start_ok && ramp.iter().all(|&p| domain.contains(p)) && !self.kept.crosses_any(&w_ramp)) {
                            return None;
                        }
                        let wk = trial.walk_until(&w_ramp, self.read, self.bound + 1e-9);
                        if wk.0 > self.bound + 1e-9 {
                            return None;
                        }
                        note_worst(&mut wk_max, wk);
                        add.extend(ramp);
                        let tail_keep = (ring.len() * 2 + 16).min(sp.len());
                        let mut check_sp = sp[sp.len() - tail_keep..].to_vec();
                        check_sp.extend_from_slice(&add);
                        if super::first_crossing(std::slice::from_ref(&check_sp)).is_some() {
                            return None;
                        }
                        Some((add, trial, wk_max))
                    };
                    let stepped = try_spiral_step(&self.ras, &spiral, None).or_else(|| {
                        last_closed_ring
                            .as_deref()
                            .and_then(|pr| try_spiral_step(&self.ras, &spiral, Some(pr)))
                    });
                    if let Some((add, trial, wk)) = stepped {
                        note_worst(&mut self.worst, wk);
                        self.ras = trial;
                        spiral.extend(add);
                        last_closed_ring = Some(ring);
                        spiral_fs = spiral_fs.min(fs);
                        committed += 1;
                        self.balanced_rounds += 1;
                        cur_d = dk;
                        closed_ok = true;
                        break;
                    }
                }
                if closed_ok || skipped_air_ring {
                    continue;
                }
            }

            // Otherwise flush any active closed spiral and emit open runs of `off`.
            committed += flush_spiral(self, &mut spiral, &mut last_closed_ring, spiral_fs)?;
            spiral_fs = 1.0;
            cur_d = dk_nom;
            let dk = dk_nom;
            let off = make_off(dk)?;
            if off.is_empty() {
                continue;
            }

            // Collect biting runs from every loop of `part.offset(r + dk)`.
            let mut runs: Vec<Vec<Point2>> = Vec::new();
            for raw_loop in off.loops() {
                let ring = conformal_ring(raw_loop, self.seg, self.s.climb);
                let inside_and_bites: Vec<bool> = ring
                    .iter()
                    .map(|&p| domain.contains(p) && !self.ras.disc_clear(p, r))
                    .collect();
                if !inside_and_bites.iter().any(|&b| b) {
                    continue;
                }
                let grown = grow_inside(&inside_and_bites, &ring, domain, 2);
                for run in split_runs(&ring, &grown) {
                    if run.len() >= 2 {
                        runs.push(run);
                    }
                }
            }
            if runs.is_empty() {
                continue;
            }
            // Prefer the run on the same side (nearest midpoint) so consecutive
            // rings chain via retrace/air-chord instead of ping-ponging across the part.
            if let Some(pm) = prev_run_mid {
                runs.sort_by(|a, b| dist(a[a.len() / 2], pm).total_cmp(&dist(b[b.len() / 2], pm)));
            }
            for run in runs {
                // Skip tiny mouth-corner dust runs (< 0.4*r) during roughing sweeps
                // so they don't leave crossing stubs in front of open channel mouths.
                if len(&run) < 0.4 * r && dk > 0.5 * r {
                    continue;
                }
                let fs = pass_feed_scale(&run, &self.thin_feats, self.height_mm, d, &self.policy);
                let r_mid = run[run.len() / 2];
                // Split against kept paths and extract ALL safe sub-runs (so a single
                // concave waist corner like tall-web's boss junction never skips the
                // rest of the conformal loop!).
                for raw_piece in self.kept.split(&run) {
                    if raw_piece.len() < 2 || self.tick_work(1) {
                        continue;
                    }
                    let mut rem = raw_piece;
                    for _sub in 0..8 {
                        if rem.len() < 2 || self.tick_work(self.cell_weight) {
                            break;
                        }
                        let prepared = if self.ras.disc_clear(rem[0], r) {
                            rem.clone()
                        } else if let Some(led) = lead_from_air(&rem, &self.ras, &self.kept, self.center, r, step_w, self.rim, self.bound, self.s.climb) {
                            led
                        } else {
                            rem.clone()
                        };
                        let mut sub_trial = self.ras.clone();
                        let wk = sub_trial.walk_until(&prepared, self.read, self.bound + 1e-9);
                        if wk.0 <= self.bound + 1e-9 {
                            let allow_retrace = near_thin || !self.thin_feats.is_empty();
                            if self.commit_piece(prepared, fs, true, allow_retrace)? {
                                prev_run_mid = Some(r_mid);
                                committed += 1;
                                if !self.thin_feats.is_empty() {
                                    self.balanced_rounds += 1;
                                }
                            }
                            break;
                        }
                        let mut pref_trial = self.ras.clone();
                        let (pref, _) = safe_prefix(&prepared, &mut pref_trial, self.read, self.bound + 1e-9);
                        let pref_len_mm = len(&pref);
                        let allow_retrace = near_thin || !self.thin_feats.is_empty();
                        if pref.len() >= 2
                            && self.ras.standing().saturating_sub(pref_trial.standing()) >= 4
                            && self.commit_piece(pref, fs, true, allow_retrace)?
                        {
                            prev_run_mid = Some(r_mid);
                            committed += 1;
                            if !self.thin_feats.is_empty() {
                                self.balanced_rounds += 1;
                            }
                        }
                        // Advance past the overloaded corner by `pref_len_mm + 0.5*r` and continue.
                        let Some(next_rem) = trim_front_prefix(&rem, pref_len_mm + 0.5 * r) else {
                            break;
                        };
                        rem = next_rem;
                    }
                }
            }
        }

        committed += flush_spiral(self, &mut spiral, &mut last_closed_ring, spiral_fs)?;
        Ok(committed)
    }

    /// Clear a narrow open-ended channel or punch a narrow centerline entry
    /// corridor into a wide open bay using CamCraft's non-crossing trochoidal
    /// front arcs (`trochoid::front_arcs`) marching monotonically from the open
    /// mouth along `n_in`. Returns the number of committed arcs.
    fn clear_channel_trochoid(
        &mut self,
        piece: &Region,
        n_in: Point2,
        mouth_pt: Point2,
        mouth_w: f64,
        max_rho: Option<f64>,
        f_scale: f64,
    ) -> Result<usize, GenError> {
        let r = self.s.r;
        let d = 2.0 * r;
        let t_perp = Point2::new(-n_in.y, n_in.x);
        let u_mid = mouth_pt.x * t_perp.x + mouth_pt.y * t_perp.y;
        let (mut s_min, mut s_max) = (f64::INFINITY, f64::NEG_INFINITY);
        for l in piece.loops() {
            for &p in l.points() {
                let s = p.x * n_in.x + p.y * n_in.y;
                s_min = s_min.min(s);
                s_max = s_max.max(s);
            }
        }
        if !(s_min.is_finite() && s_max.is_finite() && s_max - s_min > 0.5 * r) {
            return Ok(0);
        }
        let pt = |s: f64, u: f64| Point2::new(s * n_in.x + u * t_perp.x, s * n_in.y + u * t_perp.y);

        // Measure actual `center` half-width across the mouth along `t_perp`.
        let s_probe = (s_min + 0.5 * (s_max - s_min).min(d)).min(s_max - 0.5 * r).max(s_min);
        let probe_c = pt(s_probe, u_mid);
        if !self.center.contains(probe_c) {
            return Ok(0);
        }
        let mut half_pos = 0.0f64;
        let mut half_neg = 0.0f64;
        let step_u = (0.02 * r).clamp(0.015, 0.05);
        let u_cap = mouth_w.max(2.0 * d);
        while half_pos + step_u <= u_cap && self.center.contains(pt(s_probe, u_mid + half_pos + step_u)) {
            half_pos += step_u;
        }
        while half_neg + step_u <= u_cap && self.center.contains(pt(s_probe, u_mid - half_neg - step_u)) {
            half_neg += step_u;
        }
        let u_c = u_mid + 0.5 * (half_pos - half_neg);
        let half_w = 0.5 * (half_pos + half_neg);
        // On full-width narrow channels (max_rho = None), push `rho` within 0.008 mm
        // of `half_w` so the continuous zig-zag trochoid cleans straight to both walls
        // inside the 0.01 mm audit guard (zero leftover wall-skin slivers!).
        let rho = match max_rho {
            Some(cap) => (half_w - 0.04 * r).min(cap),
            None => (half_w - 0.008).min(1.25 * r),
        };
        if rho < 0.20 * r {
            return Ok(0);
        }

        // Advance `s_end` along `n_in` while the trochoid circle stays inside `center`,
        // finishing with a fine `0.04 mm` step so the corridor punches cleanly to a
        // back wall (splitting e.g. `c-pocket` into 2 clean disjoint crescents!).
        let mut s_end = s_min;
        let mut s_cur = s_min - r;
        let s_limit = s_max + 0.5 * r;
        let probe_step = (0.20 * r).max(0.15);
        let fits_at = |sc: f64| {
            [0.0, rho, -rho]
                .iter()
                .all(|&du| self.center.contains(pt(sc, u_c + du)))
                && self.center.contains(pt(sc + rho, u_c))
        };
        while s_cur <= s_limit {
            if fits_at(s_cur) {
                s_end = s_cur;
            } else if s_cur > s_min + 0.5 * r {
                break;
            }
            s_cur += probe_step;
        }
        while s_end + 0.04 <= s_limit && fits_at(s_end + 0.04) {
            s_end += 0.04;
        }
        while s_end + 0.005 <= s_limit && fits_at(s_end + 0.005) {
            s_end += 0.005;
        }

        // Start so Arc #0's leading tip (`s_start + rho`) stands `0.05 mm` in
        // pure air outside `s_min`, and clip each entry arc at a strictly
        // monotonic line `s_cut_k = s_clip_min + k * 0.002` so consecutive
        // arcs never cross even along the mouth boundary.
        let s_clip_min = s_min - r + 0.02;
        let s_start = (s_min - r - rho - 0.05).min(s_end - self.w);
        if s_end - s_start < 0.5 * self.w {
            return Ok(0);
        }

        let spine = Spine::Open(vec![pt(s_start, u_c), pt(s_end, u_c)]);
        let ladder: Vec<f64> = SPIRAL_STEPS.iter().map(|&f| d * self.s.load * f).collect();
        let sag = (0.008 * r).clamp(0.004, 0.03);
        let mut chosen_arcs: Option<Vec<Vec<Point2>>> = None;
        for &step_s in &ladder {
            let Some(raw_arcs) = trochoid::front_arcs(&spine, rho, step_s, self.s.climb, sag) else {
                continue;
            };
            let mut valid_arcs: Vec<Vec<Point2>> = Vec::with_capacity(raw_arcs.len());
            for (ai, a) in raw_arcs.into_iter().enumerate() {
                let s_cut = s_clip_min + (ai as f64) * 0.002;
                let clipped = clip_polyline_s_ge(&a, n_in, s_cut);
                let mut cur: Vec<Point2> = Vec::new();
                let mut flush_cur = |c: &mut Vec<Point2>| {
                    if c.len() >= 2 {
                        for piece in self.kept.split(c) {
                            if piece.len() >= 2 && len(&piece) >= 0.04 * rho {
                                valid_arcs.push(piece);
                            }
                        }
                    }
                    c.clear();
                };
                for p in clipped {
                    if self.center.contains(p) {
                        cur.push(p);
                    } else {
                        flush_cur(&mut cur);
                    }
                }
                flush_cur(&mut cur);
            }
            if valid_arcs.is_empty() {
                continue;
            }
            let mut trial = self.ras.clone();
            let head = &valid_arcs[..valid_arcs.len().min(32)];
            let wk = trochoid::walk_arcs(&mut trial, head, self.read);
            if wk.0 <= self.bound + 1e-9 {
                chosen_arcs = Some(valid_arcs);
                break;
            }
        }
        let Some(arcs) = chosen_arcs else {
            return Ok(0);
        };

        if arcs.len() > 1400 {
            return Ok(0);
        }
        // Link consecutive non-crossing crescent arcs into ONE continuous
        // bi-directional ("zig-zag wave") trochoidal pass:
        //   arc[0] (-nm -> +nm) -> short step -> rev(arc[1]) (+nm -> -nm) -> ...
        // Eliminates the 2/pi (64%) lifted-return air overhead, drops channel
        // hops to 0, and clears open-ended exits in one uninterrupted stretch
        // (zero exit-breakthrough slivers!). Final wall-finishing stages remain
        // 100% climb milling.
        let mut committed = 0usize;
        let mut chain: Vec<Point2> = Vec::new();
        let mut flip = false;
        let flush_chain = |st: &mut State<'_>, ch: &mut Vec<Point2>| -> Result<usize, GenError> {
            if ch.len() < 2 {
                ch.clear();
                return Ok(0);
            }
            let path = std::mem::take(ch);
            st.erase_sweep(&path)?;
            st.kept.add(&path);
            st.passes.push(path);
            st.feed_scales.push(f_scale);
            st.tail = Some(0);
            Ok(1)
        };
        for (ai, raw_arc) in arcs.into_iter().enumerate() {
            if ai % 4 == 0 && self.tick_work(self.poly_weight.max(self.cell_weight)) {
                break;
            }
            let mut oriented = raw_arc;
            if flip {
                oriented.reverse();
            }
            if let Some(&prev_end) = chain.last() {
                let conn_len = dist(prev_end, oriented[0]);
                // Check if connecting `prev_end -> oriented[0]` keeps the chain
                // inside `center`, non-crossing (against both `kept` and `chain`),
                // and under `self.bound`.
                let mut walk_seg = Vec::with_capacity(oriented.len() + 1);
                walk_seg.push(prev_end);
                walk_seg.extend_from_slice(&oriented);
                let conn_ok = conn_len <= 1.2 * self.w.max(0.5)
                    && chord_clears(self.center, prev_end, oriented[0])
                    && !self.kept.crosses_any(&walk_seg);
                if conn_ok {
                    let mut trial = self.ras.clone();
                    let before = trial.standing();
                    let wk = trial.walk_until(&walk_seg, self.read, self.bound + 1e-9);
                    if wk.0 <= self.bound + 1e-9 && before.saturating_sub(trial.standing()) >= 1 {
                        // Fast local self-crossing check against recent tail of `chain`
                        // (monotonic crescent arcs cannot cross arcs > 4 steps back).
                        let tail_start = chain.len().saturating_sub(256);
                        let mut chk = chain[tail_start..].to_vec();
                        chk.extend_from_slice(&oriented);
                        if super::first_crossing(std::slice::from_ref(&chk)).is_none() {
                            note_worst(&mut self.worst, wk);
                            self.ras = trial;
                            if dist(prev_end, oriented[0]) <= 1e-6 {
                                chain.extend_from_slice(&oriented[1..]);
                            } else {
                                chain.extend(oriented);
                            }
                            flip = !flip;
                            continue;
                        }
                    }
                }
                // Could not chain directly: flush current chain and start a fresh one
                // on the original forward orientation.
                committed += flush_chain(self, &mut chain)?;
                if flip {
                    oriented.reverse();
                }
                flip = false;
            }
            if self.kept.crosses_any(&oriented) || super::first_crossing(std::slice::from_ref(&oriented)).is_some() {
                continue;
            }
            let mut trial = self.ras.clone();
            let before = trial.standing();
            let wk = trial.walk_until(&oriented, self.read, self.bound + 1e-9);
            if wk.0 > self.bound + 1e-9 || before.saturating_sub(trial.standing()) < 2 {
                continue;
            }
            note_worst(&mut self.worst, wk);
            self.ras = trial;
            chain = oriented;
            flip = true;
        }
        committed += flush_chain(self, &mut chain)?;
        Ok(committed)
    }

    /// Smoothly morph from `hull.offset(r + hull_stop)` down to `part.offset(r + 0.05)`
    /// inside ONE single continuous unbroken closed spiral! Because morphological
    /// closing `part.offset(r + dk + f).offset(-f)` is monotone in `(dk, f)`,
    /// shrinking `dk` from `hull_stop - 0.05` -> `0.05` while shrinking `f` from
    /// `f_max` -> `0.42 * r` produces strictly nested single-loop rings that
    /// ease into concave boss-web junctions with 0 open runs, 0 hops, 0 slivers!
    fn run_morph_hull_to_part_spiral(
        &mut self,
        hull: &Region,
        domain: &Region,
        hull_stop: f64,
    ) -> Result<usize, GenError> {
        let r = self.s.r;
        let d = 2.0 * r;
        // Do NOT intersect with `domain` (which has an interior hole for `part`,
        // turning `hull_inner` into a 2-loop region!). Domain membership is
        // checked per ring vertex below.
        let hull_inner = hull.offset(r + hull_stop - 0.02)?;
        if hull_inner.is_empty() {
            return Ok(0);
        }
        let d0 = (hull_stop - 0.06).max(0.10);
        let d1 = 0.008;
        let f_min = 0.42 * r;
        // Start with large rolling-ball radius `f_max = 80 mm` so the initial
        // sagitta across a boss-to-web span (~13 mm) is <= 0.26 mm (< 0.35*w),
        // then shrink logarithmically `f_max * (f_min/f_max)^t` so every turn
        // eases into the concave waist by a uniform ~0.35 mm!
        let f_max = 80.0f64.max(12.0 * r);

        let mut spiral: Vec<Point2> = Vec::new();
        let mut last_ring: Option<Vec<Point2>> = None;
        let mut spiral_fs = 1.0f64;
        let mut t = 0.0f64;

        for _step in 0..240 {
            crate::cancel::check_inner()?;
            if t >= 1.0 - 1e-6 || self.tick_work(1) {
                break;
            }
            let mut stepped = false;
            for &dt in &[0.12, 0.075, 0.045, 0.025, 0.012, 0.006] {
                if self.tick_work(self.poly_weight) {
                    break;
                }
                let nt = (t + dt).min(1.0);
                let dk = d0 * (1.0 - nt) + d1 * nt;
                let f = f_max * (f_min / f_max).powf(nt);
                let raw = self.part.offset(r + dk + f)?.offset(-f)?;
                let reg = raw.intersect(&hull_inner)?;
                if reg.loops().len() != 1 {
                    continue;
                }
                let ring = conformal_ring(&reg.loops()[0], self.seg, self.s.climb);
                if !ring.iter().all(|&p| domain.contains(p)) {
                    continue;
                }
                let fs = pass_feed_scale(&ring, &self.thin_feats, self.height_mm, d, &self.policy);
                let m = if ring.len() > 2 && dist(ring[0], *ring.last().unwrap()) <= 1e-6 {
                    ring.len() - 1
                } else {
                    ring.len()
                };
                if m < 4 {
                    continue;
                }
                let try_step = |st_ras: &Raster, sp: &[Point2]| -> Option<(Vec<Point2>, Raster, (f64, Point2))> {
                    let from_opt = sp.last().copied();
                    let leads: &[usize] = if from_opt.is_some() { &[4, 2, 6, 1] } else { &[0] };
                    for &lead in leads {
                        let mut trial = st_ras.clone();
                        let ramp: Vec<Point2> = if let Some(fr) = from_opt {
                            // Strictly nested inner ring: step forward & inward
                            // across the open annulus from `fr` to `ring[at + lead]`
                            // and walk `m` unique vertices (stopping 1 segment shy
                            // of `ring[start]` so the spiral never self-intersects!).
                            let at = nearest_idx(&ring, fr);
                            let start = (at + lead) % m;
                            (0..m).map(|j| ring[(start + j) % m]).collect()
                        } else {
                            ring[..m].to_vec()
                        };
                        let mut wr = Vec::with_capacity(ramp.len() + 1);
                        if let Some(pe) = from_opt {
                            wr.push(pe);
                        }
                        wr.extend_from_slice(&ramp);
                        if !(ramp.iter().all(|&p| domain.contains(p)) && !self.kept.crosses_any(&wr)) {
                            continue;
                        }
                        let wk = trial.walk_until(&wr, self.read, self.bound + 1e-9);
                        if wk.0 > self.bound + 1e-9 {
                            continue;
                        }
                        let tail_keep = (m * 2 + 16).min(sp.len());
                        let mut chk = sp[sp.len() - tail_keep..].to_vec();
                        chk.extend_from_slice(&ramp);
                        if super::first_crossing(std::slice::from_ref(&chk)).is_some() {
                            continue;
                        }
                        return Some((ramp, trial, wk));
                    }
                    None
                };
                if let Some((add, trial, wk)) = try_step(&self.ras, &spiral) {
                    note_worst(&mut self.worst, wk);
                    self.ras = trial;
                    spiral.extend(add);
                    last_ring = Some(ring);
                    spiral_fs = spiral_fs.min(fs);
                    self.balanced_rounds += 1;
                    t = nt;
                    stepped = true;
                    break;
                }
            }
            if !stepped {
                break;
            }
        }

        // Close final `t = 1.0` ring inside the SAME spiral!
        if let Some(ring) = last_ring.take() {
            let at = nearest_idx(&ring, spiral.last().copied().unwrap_or(ring[0]));
            let close: Vec<Point2> = ring[at..].iter().chain(&ring[1..=at]).copied().collect();
            let mut wc = Vec::with_capacity(close.len() + 1);
            if let Some(&pe) = spiral.last() {
                wc.push(pe);
            }
            wc.extend_from_slice(&close);
            let mut chk = spiral.clone();
            chk.extend_from_slice(&close);
            if !self.kept.crosses_any(&wc) && super::first_crossing(std::slice::from_ref(&chk)).is_none() {
                let mut trial = self.ras.clone();
                let wk = trial.walk_until(&wc, self.read, self.bound + 1e-9);
                if wk.0 <= self.bound + 1e-9 {
                    note_worst(&mut self.worst, wk);
                    self.ras = trial;
                    spiral.extend(close);
                }
            }
        }
        if spiral.len() >= 2 {
            self.erase_sweep(&spiral)?;
            self.kept.add(&spiral);
            self.passes.push(spiral);
            self.feed_scales.push(spiral_fs);
            self.tail = Some(0);
            return Ok(1);
        }
        Ok(0)
    }

    /// Clear one connected residual stock component `comp` inside `domain` from
    /// outermost `part.offset(r + dk)` down to `0.05` as ONE continuous
    /// non-crossing zig-zag conformal pass (eliminating inter-component hops,
    /// wall-to-wall air travel, and multi-stretch thinning slivers on pockets
    /// like `c-pocket`'s top/bottom crescents and exterior blank corners!).
    fn clear_component_conformal_zigzag(
        &mut self,
        target_part: &Region,
        comp: &Region,
        domain: &Region,
        step_scale: f64,
        stop_dist: f64,
    ) -> Result<usize, GenError> {
        let r = self.s.r;
        let d = 2.0 * r;
        let w_nom = (self.w * step_scale).max(0.25 * self.w);
        let target_d = stop_dist.max(0.008);
        let comp_dom = comp.offset(r + 0.5 * w_nom)?.intersect(domain)?;
        if comp_dom.is_empty() {
            return Ok(0);
        }
        let (lo_c, hi_c) = match comp.bounds() {
            Some(b) => b,
            None => return Ok(0),
        };
        let (lo_p, hi_p) = target_part.bounds().unwrap_or((lo_c, hi_c));
        let lo = Point2::new(lo_c.x.min(lo_p.x), lo_c.y.min(lo_p.y));
        let hi = Point2::new(hi_c.x.max(hi_p.x), hi_c.y.max(hi_p.y));
        let max_probe = dist(lo, hi) + r;
        let mut d_max = 0.0f64;
        let probe_step = (0.75 * w_nom).max(0.3);
        let mut probe_d = target_d;
        while probe_d <= max_probe {
            if self.tick_work(self.poly_weight) {
                return Ok(0);
            }
            let off = target_part.offset(r + probe_d)?;
            let mut touches = false;
            for l in off.loops() {
                let ring = densify(l.points(), self.seg.max(0.5), true);
                if ring.iter().any(|&p| comp_dom.contains(p) && !self.ras.disc_clear(p, r)) {
                    touches = true;
                    break;
                }
            }
            if touches {
                d_max = probe_d;
            } else if probe_d > d_max + 2.0 * r {
                break;
            }
            probe_d += probe_step;
        }
        if d_max <= target_d + 1e-4 {
            return Ok(0);
        }

        let target_is_convex = {
            let pts: Vec<Point2> = target_part.loops().iter().flat_map(|l| l.points().iter().copied()).collect();
            target_part.loops().len() == 1
                && Loop::convex_hull(&pts)
                    .ok()
                    .flatten()
                    .and_then(|h| Region::new(vec![h]).ok())
                    .is_some_and(|hull| (hull.area() - target_part.area()).abs() <= 1e-3 * hull.area().max(1.0))
        };

        let n_steps = ((d_max - target_d) / w_nom).ceil().max(1.0) as usize;
        let step_w = (d_max - target_d) / n_steps as f64;
        let mut chain: Vec<Point2> = Vec::new();
        let mut chain_fs = 1.0f64;
        let mut committed = 0usize;

        let flush_chain = |st: &mut State<'_>, ch: &mut Vec<Point2>, fs: f64| -> Result<usize, GenError> {
            if ch.len() < 2 {
                ch.clear();
                return Ok(0);
            }
            let path = std::mem::take(ch);
            for piece in st.kept.split(&path) {
                if piece.len() >= 2 && super::first_crossing(std::slice::from_ref(&piece)).is_none() {
                    st.erase_sweep(&piece)?;
                    st.kept.add(&piece);
                    st.passes.push(piece);
                    st.feed_scales.push(fs);
                    st.tail = Some(0);
                }
            }
            Ok(1)
        };

        let mut cur_d = d_max + step_w;
        let fracs: &[f64] = if target_is_convex { &[1.0] } else { &[1.0, 0.60, 0.36, 0.22] };
        for _step in 0..(n_steps * 5 + 16) {
            crate::cancel::check_inner()?;
            if cur_d <= target_d + 1e-6 || self.tick_work(1) {
                break;
            }
            // Pick the largest step fraction whose arc runs don't spike engagement
            // on concave interior arcs (`c-pocket` crescents).
            let mut chosen_dk = (cur_d - step_w).max(target_d);
            let mut chosen_runs: Vec<Vec<Point2>> = Vec::new();
            for (fi, &frac) in fracs.iter().enumerate() {
                if self.tick_work(self.poly_weight) {
                    break;
                }
                let dk = (cur_d - frac * step_w).max(target_d);
                let off = if target_is_convex {
                    target_part.offset(r + dk)?
                } else {
                    let fillet_r = (0.45 * r).min(0.18 * r + 0.4 * dk);
                    let off_s = target_part.offset(r + dk + fillet_r)?.offset(-fillet_r)?;
                    if off_s.is_empty() { target_part.offset(r + dk)? } else { off_s }
                };
                if off.is_empty() {
                    continue;
                }
                let mut runs: Vec<Vec<Point2>> = Vec::new();
                for raw_loop in off.loops() {
                    let ring = conformal_ring(raw_loop, self.seg, self.s.climb);
                    let bites: Vec<bool> = ring
                        .iter()
                        .map(|&p| comp_dom.contains(p) && !self.ras.disc_clear(p, r))
                        .collect();
                    if !bites.iter().any(|&b| b) {
                        continue;
                    }
                    for run in split_runs(&ring, &bites) {
                        if run.len() >= 2 && len(&run) >= 0.25 * r {
                            runs.push(run);
                        }
                    }
                }
                let last_frac = fi + 1 == fracs.len();
                if runs.is_empty() {
                    chosen_dk = dk;
                    chosen_runs = runs;
                    break;
                }
                let fits_clean = last_frac || {
                    let mut all_ok = true;
                    for run in &runs {
                        if self.tick_work(self.cell_weight) {
                            all_ok = false;
                            break;
                        }
                        let mut tr = self.ras.clone();
                        let ok = if let Some(&pe) = chain.last() {
                            let d_fwd = dist(pe, run[0]);
                            let d_rev = dist(pe, *run.last().unwrap());
                            let mut ws = Vec::with_capacity(run.len() + 1);
                            ws.push(pe);
                            if d_fwd <= d_rev {
                                ws.extend_from_slice(run);
                            } else {
                                ws.extend(run.iter().rev().copied());
                            }
                            tr.walk_until(&ws, self.read, self.bound + 1e-9).0 <= self.bound + 1e-9
                        } else {
                            tr.walk_until(run, self.read, self.bound + 1e-9).0 <= self.bound + 1e-9
                        };
                        if !ok {
                            all_ok = false;
                            break;
                        }
                    }
                    all_ok
                };
                if fits_clean {
                    chosen_dk = dk;
                    chosen_runs = runs;
                    break;
                }
            }
            cur_d = chosen_dk;
            let mut runs = chosen_runs;
            if runs.is_empty() {
                continue;
            }
            // Prefer the run closest to `chain.last()` (or longest when starting).
            if let Some(&pe) = chain.last() {
                runs.sort_by(|a, b| {
                    let da = dist(pe, a[0]).min(dist(pe, *a.last().unwrap()));
                    let db = dist(pe, b[0]).min(dist(pe, *b.last().unwrap()));
                    da.total_cmp(&db)
                });
            } else {
                runs.sort_by(|a, b| len(b).total_cmp(&len(a)));
            }
            for run in runs {
                let fs = pass_feed_scale(&run, &self.thin_feats, self.height_mm, d, &self.policy);
                for raw_piece in self.kept.split(&run) {
                    if raw_piece.len() < 2 || self.tick_work(self.cell_weight) {
                        continue;
                    }
                    // Try connecting to `chain` in whichever orientation has closer start endpoint.
                    let mut chained = false;
                    if let Some(&prev_end) = chain.last() {
                        let d_fwd = dist(prev_end, raw_piece[0]);
                        let d_rev = dist(prev_end, *raw_piece.last().unwrap());
                        let mut rev_piece = raw_piece.clone();
                        rev_piece.reverse();
                        let candidates = if d_fwd <= d_rev {
                            [(&raw_piece, d_fwd), (&rev_piece, d_rev)]
                        } else {
                            [(&rev_piece, d_rev), (&raw_piece, d_fwd)]
                        };
                        for (cand, cd) in candidates {
                            if cd > 3.5 * d || !chord_clears(domain, prev_end, cand[0]) {
                                continue;
                            }
                            let mut walk_seg = Vec::with_capacity(cand.len() + 1);
                            walk_seg.push(prev_end);
                            walk_seg.extend_from_slice(cand);
                            if self.kept.crosses_any(&walk_seg) {
                                continue;
                            }
                            let mut trial = self.ras.clone();
                            let before = trial.standing();
                            let wk = trial.walk_until(&walk_seg, self.read, self.bound + 1e-9);
                            let (use_pts, use_ras, use_wk) = if wk.0 <= self.bound + 1e-9 {
                                (cand.clone(), trial, wk)
                            } else {
                                let mut pt_ras = self.ras.clone();
                                let (pref, pwk) = safe_prefix(&walk_seg, &mut pt_ras, self.read, self.bound + 1e-9);
                                if pref.len() >= 3 && self.ras.standing().saturating_sub(pt_ras.standing()) >= 4 {
                                    (pref[1..].to_vec(), pt_ras, pwk)
                                } else {
                                    continue;
                                }
                            };
                            if before.saturating_sub(use_ras.standing()) < 2 {
                                continue;
                            }
                            let tail_keep = (use_pts.len() * 3 + 64).min(chain.len());
                            let mut chk = chain[chain.len() - tail_keep..].to_vec();
                            chk.extend_from_slice(&use_pts);
                            if super::first_crossing(std::slice::from_ref(&chk)).is_none() {
                                note_worst(&mut self.worst, use_wk);
                                self.ras = use_ras;
                                if dist(prev_end, use_pts[0]) <= 1e-6 {
                                    chain.extend_from_slice(&use_pts[1..]);
                                } else {
                                    chain.extend(use_pts);
                                }
                                chain_fs = chain_fs.min(fs);
                                chained = true;
                                break;
                            }
                        }
                    }
                    if chained {
                        continue;
                    }
                    // Start a fresh chain if we couldn't bridge safely.
                    committed += flush_chain(self, &mut chain, chain_fs)?;
                    chain_fs = fs;
                    let prep = if self.ras.disc_clear(raw_piece[0], r) {
                        raw_piece
                    } else if let Some(led) = lead_from_air(&raw_piece, &self.ras, &self.kept, self.center, r, step_w, self.rim, self.bound, self.s.climb) {
                        led
                    } else {
                        raw_piece
                    };
                    if self.kept.crosses_any(&prep) || super::first_crossing(std::slice::from_ref(&prep)).is_some() {
                        continue;
                    }
                    let mut trial = self.ras.clone();
                    let before = trial.standing();
                    let wk = trial.walk_until(&prep, self.read, self.bound + 1e-9);
                    let (use_pts, use_ras, use_wk) = if wk.0 <= self.bound + 1e-9 {
                        (prep, trial, wk)
                    } else {
                        let mut pt_ras = self.ras.clone();
                        let (pref, pwk) = safe_prefix(&prep, &mut pt_ras, self.read, self.bound + 1e-9);
                        if pref.len() >= 2 && self.ras.standing().saturating_sub(pt_ras.standing()) >= 4 {
                            (pref, pt_ras, pwk)
                        } else {
                            continue;
                        }
                    };
                    if before.saturating_sub(use_ras.standing()) >= 2 {
                        note_worst(&mut self.worst, use_wk);
                        self.ras = use_ras;
                        chain = use_pts;
                    }
                }
            }
        }

        committed += flush_chain(self, &mut chain, chain_fs)?;
        Ok(committed)
    }

    /// Fallback constant-engagement front pass (`loops::cleared_loops` on
    /// `active ∪ part`) for any irregular cusp or residual pocket not covered
    /// by conformal offsets or trochoid channels.
    fn step_fallback_front(&mut self, domain: &Region, start_rung: &mut usize) -> Result<bool, GenError> {
        if self.tick_work(self.poly_weight * 8) {
            return Ok(false);
        }
        let active = self.active_mat()?;
        if active.area() < MIN_REM_CELLS * self.ras.h * self.ras.h {
            return Ok(false);
        }
        let solid = active.union(self.part)?;
        let d = 2.0 * self.s.r;
        let r0 = (*start_rung).saturating_sub(1);
        for (ri, &f) in THIN_STEPS.iter().enumerate().skip(r0) {
            if self.tick_work(self.poly_weight * 25) {
                return Ok(false);
            }
            let e = (self.s.r - d * self.s.load * f).max(0.02 * self.s.r);
            let loop_smooth = if ri >= 3 { self.s.smooth.min(0.20 * self.s.r) } else { self.s.smooth.min(0.35 * self.s.r) };
            let room = loops::cleared_loops(
                &solid,
                e,
                domain,
                (self.s.climb, self.seg, loop_smooth),
                (&self.ras, self.rim, 0.5 * self.bound, self.bite),
            )?;
            let mut segs: Vec<Vec<Point2>> = Vec::new();
            for l in room.iter().filter(|l| l.front > 2.0 * self.ras.h) {
                for seg_pts in l.segments(0.0, 2.0 * self.s.smooth) {
                    if seg_pts.len() >= 2 {
                        segs.push(seg_pts);
                    }
                }
            }
            if segs.is_empty() {
                continue;
            }
            segs.sort_by(|a, b| len(b).total_cmp(&len(a)));
            let last_rung = ri + 1 == THIN_STEPS.len();
            for seg_pts in &segs {
                let fs = pass_feed_scale(seg_pts, &self.thin_feats, self.height_mm, d, &self.policy);
                for raw in self.kept.split(seg_pts) {
                    if raw.len() < 2 {
                        continue;
                    }
                    let prep = if self.ras.disc_clear(raw[0], self.s.r) {
                        raw
                    } else if let Some(led) = lead_from_air(&raw, &self.ras, &self.kept, self.center, self.s.r, self.w * f, self.rim, self.bound, self.s.climb) {
                        led
                    } else {
                        continue;
                    };
                    let mut trial = self.ras.clone();
                    let wk = trial.walk_until(&prep, self.read, self.bound + 1e-9);
                    let cand = if wk.0 <= self.bound + 1e-9 {
                        Some((prep, trial))
                    } else {
                        let mut pt = self.ras.clone();
                        let (pref, _) = safe_prefix(&prep, &mut pt, self.read, self.bound + 1e-9);
                        (pref.len() >= 2 && self.ras.standing().saturating_sub(pt.standing()) >= 4).then_some((pref, pt))
                    };
                    if let Some((piece, next_ras)) = cand {
                        // Prospective wrap/attachment risk check + half-moon fallback.
                        if self.thr > self.ras.h {
                            if self.tick_work(self.poly_weight * 12) {
                                return Ok(false);
                            }
                            let (_, next_pcs) = self.wall_map.describe_raster(&next_ras);
                            if let Some(bad) = next_pcs.iter().find(|p| {
                                !p.backed && p.thin && p.wrap_deg > self.policy.wrap_trigger_deg && p.attachment_mm < 2.0 * self.thr
                            }) {
                                if !last_rung {
                                    continue;
                                }
                                let cap_r = self.s.r.max(2.0 * self.thr);
                                if let Some(cap) = support_cap(&active, self.part, bad.centroid, cap_r, 0.05)? {
                                    self.reserved_caps.push(cap);
                                    self.half_moons += 1;
                                    return Ok(true);
                                }
                            }
                        }
                        if self.commit_piece(piece, fs, true, true)? {
                            *start_rung = ri;
                            return Ok(true);
                        }
                    }
                }
            }
        }
        Ok(false)
    }

    /// Rounded wall-cleanup laps on `domain` (`0.5*r -> 0.25*r -> 0.0`) where any
    /// wall cusp remains, chained in-plane when possible.
    fn run_wall_laps(&mut self, domain: &Region) -> Result<(), GenError> {
        if self.rem_mat.area() <= 2.0 * self.ras.h * self.ras.h {
            return Ok(());
        }
        let r = self.s.r;
        let d = 2.0 * r;
        for &rf in &[0.5, 0.25, 0.0] {
            let (laps, _) = wall::laps(domain, self.s.climb, rf * r, self.seg);
            for lap in laps {
                let bites: Vec<bool> = lap.iter().map(|&p| !self.ras.disc_clear(p, r)).collect();
                if !bites.iter().any(|&b| b) {
                    continue;
                }
                let grown = super::air_chain::grow_marks(&bites);
                for run in split_runs(&lap, &grown) {
                    if run.len() < 2 {
                        continue;
                    }
                    let fs = pass_feed_scale(&run, &self.thin_feats, self.height_mm, d, &self.policy);
                    for piece in self.kept.split(&run) {
                        if piece.len() < 2 {
                            continue;
                        }
                        if self.tick_work(self.poly_weight.max(self.cell_weight) * 2) {
                            return Ok(());
                        }
                        let mut trial = self.ras.clone();
                        let wk = trial.walk_until(&piece, self.read, self.bound + 1e-9);
                        if wk.0 <= self.bound + 1e-9 {
                            let _ = self.commit_piece(piece, fs, true, true)?;
                        } else {
                            let mut pt = self.ras.clone();
                            let (pref, _) = safe_prefix(&piece, &mut pt, self.read, self.bound + 1e-9);
                            if pref.len() >= 2 {
                                let _ = self.commit_piece(pref, fs, true, true)?;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// Plan one planar open-side level with thin-wall, thin-island, and open-bay
/// protection. Returns `Ok(None)` when the level has no air access or has no
/// thin features / open bays / flush open channels requiring this planner.
pub(crate) fn plan_thin_aware(
    center: &Region,
    stock: &Region,
    s: &AdaptiveSpec,
    height_mm: f64,
    policy: ThinWallPolicy,
) -> Result<Option<ThinPlan>, GenError> {
    if !(s.r > 0.0 && s.load > 0.0 && s.load < 1.0 && s.tol > -0.5) {
        return Err(GenError::Invalid("thin-wall adaptive plan needs positive radius and load".into()));
    }
    let r = s.r;
    let d = 2.0 * r;
    let w = d * s.load;
    let seg = (r / 4.0).clamp(0.2, 1.0);

    let reach = center.offset(r)?;
    let mat = reach.intersect(stock)?;
    if mat.is_empty() || center.difference(stock)?.area() <= r * r * 1e-3 {
        return Ok(None);
    }

    let part = stock.difference(&reach)?;
    let part_verts: usize = part.loops().iter().map(|l| l.points().len()).sum();
    let scan_h = (d / 30.0).clamp(0.15, 0.5);
    let thin_feats = detect_thin_features(&part, height_mm, d, scan_h, &policy)?;
    let open_bays = detect_open_bays(&part, &mat, stock, r)?;

    let first_front = stock.offset(r - w)?;
    let air_spiral_fits = first_front.loops().len() == 1
        && first_front
            .loops()
            .first()
            .is_some_and(|l| l.points().iter().all(|&p| center.contains(p)));

    // Engage only when the level actually has thin features or open concave bays/channels
    // so thick convex/simple parts keep CamCraft's existing planner byte-for-byte.
    if thin_feats.is_empty() && open_bays.is_empty() {
        return Ok(None);
    }

    let recommended_band_mm = thin_feats
        .iter()
        .filter_map(|f| f.recommended_band_mm)
        .fold(None, |acc: Option<f64>, b| Some(acc.map_or(b, |a| a.min(b))));

    let mut ras = Raster::from_region(&mat, d / GRID_PER_D, 3.0 * r)?;
    ras.open_air(&stock.offset(4.0 * r)?.difference(stock)?);
    let ras0 = ras.clone();
    let rim = crate::quality::rim_for(d, ras.h);
    let bound = deg_at_rim(s.load * (1.0 + s.tol.max(0.0)), d, rim);
    let bite = deg_at_rim(BITE_LOAD, d, rim);
    let read = (r, rim, r / 10.0);
    let wall_map = WallMap::from_raster(&ras0, height_mm, d, policy);
    let thr = policy.threshold(height_mm, d, None);
    let poly_weight = (part_verts / 40).clamp(1, 25);
    let (rx, ry) = ras0.dims();
    let cell_weight = (rx.saturating_mul(ry) / 250_000).clamp(1, 20);

    let mut st = State {
        center,
        part: &part,
        s: *s,
        height_mm,
        policy,
        thin_feats,
        wall_map,
        thr,
        w,
        seg,
        rim,
        bound,
        bite,
        read,
        ras,
        rem_mat: mat.clone(),
        kept: Kept::default(),
        passes: Vec::new(),
        feed_scales: Vec::new(),
        tail: None,
        worst: (0.0, s.start),
        reserved_caps: Vec::new(),
        half_moons: 0,
        balanced_rounds: 0,
        work_ops: 0,
        poly_weight,
        cell_weight,
    };

    // Stage 0: Continuous inward exterior air-side spiral (`stock.offset`).
    // Always runs when open bays exist (clears exterior blank margin before
    // Stage 2); on pure exterior parts (`open_bays.is_empty()`), runs only
    // when the blank has wide all-around margin (>= 3.5*w inside `stock` around
    // `part.offset(r)` — e.g. `narrow-island`, stopping >= 2*w clear of `part`
    // so Stage 1's final closed rings never get clipped!). On `thin-rib` and
    // `tall-web` (where the rib/web approaches the blank edge), skips Stage 0
    // so Stage 1 runs unbroken smoothed conformal offsets all the way to `d=0.005`.
    let part_hull: Option<Region> = {
        let pts: Vec<Point2> = part.loops().iter().flat_map(|l| l.points().iter().copied()).collect();
        Loop::convex_hull(&pts)
            .ok()
            .flatten()
            .and_then(|h| Region::new(vec![h]).ok())
    };
    let part_is_convex_top = part.loops().len() == 1
        && part_hull
            .as_ref()
            .is_some_and(|hull| (hull.area() - part.area()).abs() <= 1e-3 * hull.area().max(1.0));
    // Check whether `convex_hull(part)` is rectangular (filling >= 92% of its
    // bounding box, e.g. `open-pocket` & `wide-slot`) vs rounded (`c-pocket`,
    // `hull_fill = pi/4 = 0.785`). Stage 0 runs on all open-bay shapes; on
    // rounded exteriors (`!hull_is_rect`), Stage 0 stops `>= 1.8*w` clear of
    // `hull.offset(r)` so the remaining circular exterior stays thicker than
    // `thr` (`0` slivers!) and finishes in ONE circular spiral around `hull`!
    let hull_is_rect = part_hull.as_ref().is_some_and(|hull| {
        hull.bounds().is_some_and(|(lo, hi)| {
            let bb = ((hi.x - lo.x) * (hi.y - lo.y)).max(1e-9);
            hull.area() / bb >= 0.92
        })
    });
    let run_stage0 = air_spiral_fits && !open_bays.is_empty() && hull_is_rect;
    if run_stage0 {
        let check_whisker = !st.thin_feats.is_empty() && st.thr > st.ras.h;
        let mut spiral: Vec<Point2> = Vec::new();
        let mut last_closed: Option<Vec<Point2>> = None;
        let mut cur_off = r;
        for step_idx in 0..MAX_STEPS {
            crate::cancel::check_inner()?;
            if st.tick_work(1) {
                break;
            }
            let mut accepted = None;
            for &frac in &[1.0, 0.75, 0.55] {
                let next_off = cur_off - frac * w;
                let front = stock.offset(next_off)?;
                if front.loops().len() != 1 {
                    accepted = None;
                    break;
                }
                let ring = conformal_ring(&front.loops()[0], seg, s.climb);
                if !ring.iter().all(|&p| center.contains(p)) {
                    accepted = None;
                    break;
                }
                let from = spiral.last().copied().unwrap_or(ring[0]);
                let gap = if step_idx == 0 { frac * w + AIR_GAP } else { frac * w };
                let ramp = ramp_onto(&ring, from, gap, s.climb);
                if step_idx == 0 && !(center.contains(ramp[0]) && st.ras.disc_clear(ramp[0], r)) {
                    accepted = None;
                    break;
                }
                if !ramp.iter().all(|&p| center.contains(p)) {
                    continue;
                }
                let mut trial = st.ras.clone();
                let wk = trial.walk_until(&ramp, read, bound + 1e-9);
                if wk.0 <= bound + 1e-9 {
                    if check_whisker {
                        if st.tick_work(st.poly_weight * 8) {
                            accepted = None;
                            break;
                        }
                        let mut close_trial = trial.clone();
                        let at = nearest_idx(&ring, ramp.last().copied().unwrap_or(ring[0]));
                        let close_pts: Vec<Point2> = ring[at..].iter().chain(&ring[1..=at]).copied().collect();
                        close_trial.walk(&close_pts, read.0, read.1, read.2);
                        let (_, pcs) = st.wall_map.describe_raster(&close_trial);
                        if pcs.iter().any(|p| p.thin && !p.backed) {
                            accepted = None;
                            break;
                        }
                    }
                    accepted = Some((next_off, ring, ramp, trial, wk));
                    break;
                }
            }
            let Some((next_off, ring, ramp, trial, wk)) = accepted else {
                break;
            };
            note_worst(&mut st.worst, wk);
            st.ras = trial;
            spiral.extend(ramp);
            last_closed = Some(ring);
            cur_off = next_off;
        }
        if let Some(ring) = last_closed.take() {
            let at = nearest_idx(&ring, spiral.last().copied().unwrap_or(ring[0]));
            let close: Vec<Point2> = ring[at..].iter().chain(&ring[1..=at]).copied().collect();
            let wk = st.ras.walk(&close, read.0, read.1, read.2);
            note_worst(&mut st.worst, wk);
            spiral.extend(close);
            for piece in st.kept.split(&spiral) {
                if piece.len() >= 2 {
                    st.erase_sweep(&piece)?;
                    st.kept.add(&piece);
                    st.passes.push(piece);
                    st.feed_scales.push(1.0);
                    st.tail = Some(0);
                }
            }
        }
    }

    // Helper: clear exterior wings/corners outside the largest `hull.offset(r + d)`
    // that fits strictly inside `center` (one continuous zig-zag pass per wing/corner),
    // so the subsequent conformal spiral around `hull` starts cleanly in air and stays
    // 100% unbroken with 0 fragmented corner passes!
    let clear_wings_outside_inscribed = |st: &mut State<'_>, hull: &Region| -> Result<Option<f64>, GenError> {
        let Some((lo_s, hi_s)) = stock.bounds() else {
            return Ok(None);
        };
        let mut lo_d = 0.0f64;
        let mut hi_d = dist(lo_s, hi_s);
        let fits = |dk: f64| -> Result<bool, GenError> {
            let off = hull.offset(r + dk)?;
            Ok(off.loops().len() == 1
                && densify(off.loops()[0].points(), seg.max(0.5), true)
                    .iter()
                    .all(|&p| center.contains(p)))
        };
        if !fits(0.02)? {
            return Ok(None);
        }
        for _ in 0..14 {
            let mid = 0.5 * (lo_d + hi_d);
            if fits(mid)? {
                lo_d = mid;
            } else {
                hi_d = mid;
            }
        }
        if lo_d <= 0.5 * w {
            return Ok(None);
        }
        let wing_stop = lo_d + 0.25 * w;
        let wings = st.rem_mat.difference(&hull.offset(wing_stop)?)?;
        // Erode slightly to sever any narrow wall-margin bridge connecting two
        // exterior blank corners (e.g. `c-pocket`'s flat west mouth chord).
        let erode_r = (0.25 * d).max(1.2);
        let wings_eroded = wings.offset(-erode_r)?;
        let wing_src = if wings_eroded.is_empty() { &wings } else { &wings_eroded };
        let mut wing_pcs: Vec<Region> = components(wing_src)?
            .into_iter()
            .filter(|c| c.area() >= MIN_REM_CELLS * st.ras.h * st.ras.h)
            .collect();
        wing_pcs.sort_by(|a, b| b.area().total_cmp(&a.area()));
        for wing in &wing_pcs {
            if st.over_work() {
                break;
            }
            let expanded = if wings_eroded.is_empty() {
                wing.clone()
            } else {
                let ex = wing.offset(erode_r + 0.25)?.intersect(&wings)?;
                if ex.is_empty() { wing.clone() } else { ex }
            };
            st.clear_component_conformal_zigzag(hull, &expanded, center, 1.0, wing_stop)?;
        }
        Ok(Some(lo_d))
    };

    // Always reserve `stage1_stop >= max(1.8*thr, 2*w)` before entering narrow
    // open channels on flush-stock geometries (`!air_spiral_fits && !open_bays.is_empty()`):
    // preserves backing on thin ribs (order-rib-1, 1.5) AND prevents Stage 1 from
    // poking stubs into the mouths of narrow channels (order-rib-2, 3, 5)!
    let reserve_backing = !open_bays.is_empty() && !air_spiral_fits;
    let stage1_stop = if reserve_backing { (1.8 * st.thr).max(2.0 * w) } else { 0.0 };

    // Stage 1: Exterior conformal wall-offset roughing.
    if open_bays.is_empty() && !part_is_convex_top
        && let Some(ref hull) = part_hull
    {
        let hull_stop = (1.30 * st.thr).max(1.5 * w);
        let start_d = clear_wings_outside_inscribed(&mut st, hull)?;
        st.run_conformal_offsets_from(hull, center, hull_stop, 1.0, true, false, start_d)?;
        st.run_morph_hull_to_part_spiral(hull, center, hull_stop)?;
    } else if open_bays.is_empty() {
        st.run_conformal_offsets(&part, center, 0.0, 1.0, true, false)?;
    } else if !air_spiral_fits {
        st.run_conformal_offsets(&part, center, stage1_stop, 1.0, true, false)?;
    } else if let Some(ref hull) = part_hull {
        // Rounded open-bay parts (`c-pocket`): clear the exterior corners outside
        // `hull`'s inscribed offset in 1 zig-zag pass per corner, then finish the
        // entire circular exterior down to `0.008` in ONE unbroken circular spiral!
        if !hull_is_rect {
            let start_d = clear_wings_outside_inscribed(&mut st, hull)?;
            st.run_conformal_offsets_from(hull, center, 0.0, 1.0, true, false, start_d)?;
        }
    }

    // Stage 2: Open concave bays & narrow channels (ONLY when open bays exist!).
    if !st.over_work() && !open_bays.is_empty() {
        let (lo_st, hi_st) = stock.bounds().unwrap_or((Point2::new(0.0, 0.0), Point2::new(0.0, 0.0)));
        let stock_diag = dist(lo_st, hi_st).max(1.0);
        for _pass in 0..2 {
            if st.rem_mat.area() < MIN_REM_CELLS * st.ras.h * st.ras.h {
                break;
            }
            let mut did_any = 0usize;
            let rem_pieces = components(&st.rem_mat)?;
            for piece in &rem_pieces {
                if piece.area() < MIN_REM_CELLS * st.ras.h * st.ras.h {
                    continue;
                }
                if let Some((n_in, mouth_pt, mouth_w, perp_span)) = find_open_mouth(piece, &part, center, &st.ras, r, stock_diag) {
                    let fs = pass_feed_scale(&[mouth_pt], &st.thin_feats, height_mm, d, &policy);
                    if mouth_w <= 2.3 * d {
                        did_any += st.clear_channel_trochoid(piece, n_in, mouth_pt, mouth_w, None, fs)?;
                    } else if perp_span > 2.2 * d {
                        did_any += st.clear_channel_trochoid(piece, n_in, mouth_pt, mouth_w, Some(2.2 * r), fs)?;
                    }
                }
            }
            if did_any == 0 {
                break;
            }
        }
        // Stage 2.5: When Stage 2 splits an open bay into >= 2 disjoint residual
        // components (`wide-slot` top/bottom strips, `c-pocket` top/bottom interior
        // crescents), clear each component in ONE continuous non-crossing zig-zag
        // conformal pass! (Single connected U-margins like `open-pocket` go straight
        // to Stage 3 conformal offsets for clean back-corner clearing.)
        if !st.over_work() && air_spiral_fits && st.rem_mat.area() >= MIN_REM_CELLS * st.ras.h * st.ras.h {
            // Erode by 0.08 mm to sever any hair-thin back-wall tangent pinch
            // (e.g. `c-pocket`'s circular back wall), then re-expand each bulk
            // component back into `st.rem_mat`.
            let eroded = st.rem_mat.offset(-0.08)?;
            let split_src = if eroded.is_empty() { &st.rem_mat } else { &eroded };
            let mut rem_pieces: Vec<Region> = components(split_src)?
                .into_iter()
                .filter(|p| p.area() >= MIN_REM_CELLS * st.ras.h * st.ras.h)
                .collect();
            if rem_pieces.len() >= 2 {
                rem_pieces.sort_by(|a, b| b.area().total_cmp(&a.area()));
                for piece in &rem_pieces {
                    let expanded = piece.offset(0.12)?.intersect(&st.rem_mat)?;
                    let use_piece = if expanded.is_empty() { piece } else { &expanded };
                    st.clear_component_conformal_zigzag(&part, use_piece, center, 0.72, 0.0)?;
                }
            }
        }
    }

    let total_cells = ras0.standing().max(1) as f64;
    let rest_frac = |ras: &Raster| ras.standing() as f64 / total_cells;
    let has_unsafe_thin = |st: &State<'_>| {
        st.thr > st.ras.h && st.wall_map.describe_raster(&st.ras).1.iter().any(|p| p.thin && !p.backed)
    };

    // Stage 3: Conformal wall-offset expansion into opened bays AND final cleanup
    // of any thin-rib backing reserved in Stage 1, right down to `d = 0.0`.
    if !st.over_work() && (rest_frac(&st.ras) > 0.008 || has_unsafe_thin(&st)) {
        st.run_conformal_offsets(&part, center, 0.0, 1.0, true, false)?;
        if !st.over_work() && (rest_frac(&st.ras) > 0.008 || has_unsafe_thin(&st)) {
            st.run_conformal_offsets(&part, center, 0.0, 0.65, false, false)?;
        }
    }

    // Stage 4: Fallback engagement-front sweep for any irregular residual pockets
    // (plus half-moon support cap clearing if reserved).
    if !st.over_work() && (rest_frac(&st.ras) > 0.008 || has_unsafe_thin(&st)) {
        let mut fb_rung = 0usize;
        let fb_cap = if part_verts > 80 { 10 } else { 24 };
        for _ in 0..fb_cap {
            crate::cancel::check_inner()?;
            if st.over_work() || (rest_frac(&st.ras) <= 0.006 && !has_unsafe_thin(&st)) {
                break;
            }
            if !st.step_fallback_front(center, &mut fb_rung)? {
                break;
            }
        }
    }
    let caps = std::mem::take(&mut st.reserved_caps);
    for cap in caps {
        let arc_pts = densify(&cap.wrap_arc, seg, false);
        let inside_pts: Vec<Point2> = arc_pts.into_iter().filter(|&p| center.contains(p)).collect();
        if inside_pts.len() >= 2 {
            let _ = st.commit_piece(inside_pts, 0.7, true, true)?;
        }
    }

    // Stage 5: Rounded wall-cleanup laps (`0.5*r -> 0.25*r -> 0.0`) on `center`
    // only when significant wall stock or an unbacked thin remnant remains.
    if !st.over_work() && (rest_frac(&st.ras) > 0.008 || has_unsafe_thin(&st)) {
        st.run_wall_laps(center)?;
    }

    if st.passes.is_empty() || (st.over_work() && rest_frac(&st.ras) > HSM_REST_MAX) {
        return Ok(None);
    }

    // Stage 6: Join passes with microlift returns (direct -> routed -> high -> late).
    let (mut joined_passes, joins, joined_scales, join_worst) =
        join_thin_passes(&ras0, &st.passes, &st.feed_scales, center, (r, rim, read.2, bite, bound), s.climb);
    note_worst(&mut st.worst, join_worst);

    // Sync any microlift-landed pass start `p[0]` and its in-plane retraced copies
    // onto `cl::lattice` so `microlift::profile`'s 1e-6 snap never introduces a
    // sub-micron gap (> CROSSING_TOUCH = 1e-9 mm) at a retraced pass origin.
    for (k, pass) in joined_passes.iter_mut().enumerate() {
        if joins.get(k).is_some_and(Option::is_some)
            && let Some(&p0) = pass.first()
        {
            let p0_lat = Point2::new(lattice(p0.x), lattice(p0.y));
            if center.contains(p0_lat) {
                for v in pass.iter_mut() {
                    if dist(*v, p0) <= 1e-12 {
                        *v = p0_lat;
                    }
                }
            }
        }
    }

    let rest = st.ras.standing() as f64 * st.ras.h * st.ras.h;
    let total_area = ras0.standing().max(1) as f64 * ras0.h * ras0.h;
    let mut plan = AdaptivePlan {
        passes: joined_passes,
        joins,
        feed_scales: joined_scales,
        notes: Vec::new(),
        rest,
        travel: lift::Travel::default(),
        refused: None,
    };
    plan.travel = lift::travel(&ras0, &plan.passes, &plan.joins, (r, rim, read.2, bite));
    if rest / total_area > HSM_REST_MAX || st.worst.0 > bound + 1e-6 {
        plan.refused = Some(format!(
            "thin_plan incomplete/over: rest {:.2}% (max {:.1}%), worst {:.1} deg (bound {:.1} deg), passes {}",
            100.0 * rest / total_area,
            100.0 * HSM_REST_MAX,
            st.worst.0,
            bound,
            plan.passes.len()
        ));
    }

    let worst_load = load_at_rim(st.worst.0, d, rim);
    plan.notes.push(format!(
        "adaptive: thin-wall aware plan ({} thin feature(s), {} balanced round(s), {} half-moon cap(s), worst {:.1}% of D)",
        st.thin_feats.len(),
        st.balanced_rounds,
        st.half_moons,
        worst_load * 100.0
    ));
    if let Some(band) = recommended_band_mm {
        plan.notes.push(format!(
            "adaptive: thin-wall cantilever stiffness recommends Z band height <= {:.2} mm",
            band
        ));
    }

    Ok(Some(ThinPlan {
        plan,
        worst: (worst_load, st.worst.1),
        thin_features: st.thin_feats.len(),
        half_moons: st.half_moons,
        balanced_rounds: st.balanced_rounds,
        recommended_band_mm,
    }))
}

/// Clip an open polyline to the half-plane `p · n_in >= s_cut`, linearly
/// interpolating the exact crossing point so consecutive entry arcs advance
/// monotonically in `s` without zig-zagging across the mouth line.
fn clip_polyline_s_ge(pts: &[Point2], n_in: Point2, s_cut: f64) -> Vec<Point2> {
    if pts.len() < 2 {
        return Vec::new();
    }
    let proj = |p: Point2| p.x * n_in.x + p.y * n_in.y;
    let mut out = Vec::with_capacity(pts.len() + 2);
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (sa, sb) = (proj(a), proj(b));
        let in_a = sa >= s_cut;
        let in_b = sb >= s_cut;
        if in_a && in_b {
            if out.is_empty() {
                out.push(a);
            }
            out.push(b);
        } else if !in_a && in_b {
            let t = ((s_cut - sa) / (sb - sa)).clamp(0.0, 1.0);
            let q = Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
            out.push(q);
            if dist(q, b) > 1e-6 {
                out.push(b);
            }
        } else if in_a && !in_b {
            if out.is_empty() {
                out.push(a);
            }
            let t = ((s_cut - sa) / (sb - sa)).clamp(0.0, 1.0);
            let q = Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
            if dist(a, q) > 1e-6 {
                out.push(q);
            }
        }
    }
    out
}

/// Orient one loop of `part.offset(r + d_k)` for climb/conventional milling:
/// - Outer loop (`area > 0`): `part` is INSIDE (left of CCW), so keeping `part`
///   / remaining stock on the RIGHT for climb milling reverses CCW -> CW.
/// - Hole loop (`area < 0`, interior cavity of a U/C bay): `part` is OUTSIDE
///   (left of CW hole), so keeping wall-backed stock on the RIGHT for climb
///   milling reverses CW -> CCW!
///
/// Thus `part.offset(r + d_k)` ALWAYS reverses for `climb == true`!
fn conformal_ring(l: &Loop, seg: f64, climb: bool) -> Vec<Point2> {
    let mut v: Vec<Point2> = l.points().to_vec();
    if climb {
        v.reverse();
    }
    densify(&v, seg, true)
}

/// Grow `bites` mask by `hops` samples on each side, stopping if a vertex leaves `domain`.
fn grow_inside(bites: &[bool], ring: &[Point2], domain: &Region, hops: usize) -> Vec<bool> {
    let n = bites.len();
    let mut cur = bites.to_vec();
    for _ in 0..hops {
        let mut next = cur.clone();
        for i in 0..n {
            if !domain.contains(ring[i]) {
                continue;
            }
            let prev = (i + n - 1) % n;
            let nxt = (i + 1) % n;
            if cur[prev] || cur[nxt] {
                next[i] = true;
            }
        }
        cur = next;
    }
    cur
}

/// Prepend a short clear lead-in from nearby open air onto `run[0]` when `run[0]`
/// touches stock, preferring tangent-back `-t` (0 deg entry) then cleared-side
/// oblique ramp.
#[allow(clippy::too_many_arguments)]
fn lead_from_air(
    run: &[Point2],
    ras: &Raster,
    kept: &Kept,
    center: &Region,
    r: f64,
    w: f64,
    rim: f64,
    bound: f64,
    climb: bool,
) -> Option<Vec<Point2>> {
    if run.len() < 2 {
        return None;
    }
    let p0 = run[0];
    let n0 = pass_normal(run, 0, climb);
    let t0 = {
        let l = dist(run[0], run[1]).max(1e-9);
        Point2::new((run[1].x - run[0].x) / l, (run[1].y - run[0].y) / l)
    };
    let step = (0.25 * w).clamp(0.10, 0.35 * r);
    // 1. Tangent-back (-t0) straight clear entry.
    for k in 1..=12 {
        let g = 0.25 * k as f64 * w;
        let q = Point2::new(p0.x - t0.x * g, p0.y - t0.y * g);
        if center.contains(q) && chord_clears(center, q, p0) && ras.disc_clear(q, r) {
            let lead = densify(&[q, p0], step, false);
            if !kept.crosses_any(&lead) && ras.peek(&lead, rim, 0.1 * r) <= bound + 1e-9 {
                let mut out = lead;
                out.extend_from_slice(&run[1..]);
                return Some(out);
            }
        }
    }
    // 2. Oblique ramp from cleared-side normal (+n0) onto `run`.
    let dense = densify(run, step, false);
    for k in 1..=12 {
        let mut g = 0.25 * k as f64 * w;
        let first = Point2::new(p0.x + n0.x * g, p0.y + n0.y * g);
        if !(center.contains(first) && ras.disc_clear(first, r)) {
            continue;
        }
        let mut stock = ras.clone();
        let mut pass = vec![first];
        stock.cut(first, first, r);
        let mut i = 1usize;
        let mut ok = true;
        let lim = (bound - 1.0).max(0.5 * bound);
        while i < dense.len() && g > 1e-6 {
            let prev = *pass.last().unwrap();
            let ds = dist(dense[i - 1], dense[i]);
            let ni = pass_normal(&dense, i, climb);
            let mut best: Option<(f64, f64, Point2)> = None;
            for sk in 0..=10 {
                let gj = (g + ds * (0.1 - 1.1 * sk as f64 / 10.0)).max(0.0);
                let q = if gj > 1e-6 {
                    Point2::new(dense[i].x + ni.x * gj, dense[i].y + ni.y * gj)
                } else {
                    dense[i]
                };
                if !(center.contains(q) && chord_clears(center, prev, q)) || kept.crosses_any(&[prev, q]) {
                    continue;
                }
                let deg = stock.peek(&[prev, q], rim, 0.1 * r);
                let fits = deg <= lim;
                if best.is_none_or(|(bd, bg, _)| (fits && (gj < bg || bd > lim)) || (!fits && bd > lim && deg < bd)) {
                    best = Some((deg, gj, q));
                }
            }
            let Some((bd, gj, q)) = best else {
                ok = false;
                break;
            };
            if bd > bound + 1e-9 {
                ok = false;
                break;
            }
            stock.cut(prev, q, r);
            pass.push(q);
            g = gj;
            i += 1;
        }
        if ok && pass.len() >= 2 {
            if g <= 1e-6 && i < dense.len() {
                pass.extend_from_slice(&dense[i..]);
            }
            if !kept.crosses_any(&pass) && super::first_crossing(std::slice::from_ref(&pass)).is_none() {
                return Some(pass);
            }
        }
    }
    None
}

/// Drop the first `skip_dist` mm of arc length from `pts` (leaving at least 2 points).
fn trim_front_prefix(pts: &[Point2], skip_dist: f64) -> Option<Vec<Point2>> {
    if pts.len() < 2 {
        return None;
    }
    let mut acc = 0.0;
    for i in 1..pts.len() {
        let seg_l = dist(pts[i - 1], pts[i]);
        if acc + seg_l >= skip_dist {
            let t = ((skip_dist - acc) / seg_l.max(1e-12)).clamp(0.0, 1.0);
            let p_start = Point2::new(
                pts[i - 1].x + (pts[i].x - pts[i - 1].x) * t,
                pts[i - 1].y + (pts[i].y - pts[i - 1].y) * t,
            );
            let mut out = Vec::with_capacity(pts.len() - i + 1);
            out.push(p_start);
            if dist(p_start, pts[i]) > 1e-6 {
                out.push(pts[i]);
            }
            out.extend_from_slice(&pts[i + 1..]);
            return (out.len() >= 2 && len(&out) > 1e-3).then_some(out);
        }
        acc += seg_l;
    }
    None
}

/// Walk `pts` segment by segment on `ras` in place (zero raster clones),
/// stopping right before the first segment whose contact angle exceeds `limit`.
fn safe_prefix(pts: &[Point2], ras: &mut Raster, (r, rim, step): (f64, f64, f64), limit: f64) -> (Vec<Point2>, (f64, Point2)) {
    let mut out = vec![pts[0]];
    let mut worst = (0.0f64, pts[0]);
    for w in pts.windows(2) {
        let deg = ras.peek(w, rim, step);
        if deg > limit {
            break;
        }
        note_worst(&mut worst, (deg, w[1]));
        ras.cut(w[0], w[1], r);
        out.push(w[1]);
    }
    (out, worst)
}

/// Detect true open concave bays/channels: connected components of
/// `(convex_hull(part) - part) ∩ mat` that touch outside the hull along an open
/// mouth AND are enclosed by `part` walls along at least 52% of their perimeter
/// (distinguishing true U-pockets, wide slots, C-pockets, and channels from
/// exterior open quadrants around a boss/web like `tall-web`).
fn detect_open_bays(part: &Region, mat: &Region, stock: &Region, r: f64) -> Result<Vec<Region>, GenError> {
    if part.is_empty() || mat.is_empty() {
        return Ok(Vec::new());
    }
    let pts: Vec<Point2> = part.loops().iter().flat_map(|l| l.points().iter().copied()).collect();
    let Some(hull_loop) = Loop::convex_hull(&pts)? else {
        return Ok(Vec::new());
    };
    let hull = Region::new(vec![hull_loop])?;
    let bays = hull.difference(part)?.intersect(mat)?;
    if bays.is_empty() {
        return Ok(Vec::new());
    }
    let outside_hull = stock.offset(r)?.difference(&hull)?;
    let part_band = part.offset(0.15)?;
    let mut out = Vec::new();
    for bay in components(&bays)? {
        if bay.area() < r * r * 0.25 {
            continue;
        }
        if bay.offset(0.1)?.intersect(&outside_hull)?.is_empty() {
            continue;
        }
        // Measure fraction of bay boundary backed by `part` walls.
        let (mut wall_len, mut tot_len) = (0.0f64, 0.0f64);
        for l in bay.loops() {
            let lp = l.points();
            for i in 0..lp.len() {
                let (a, b) = (lp[i], lp[(i + 1) % lp.len()]);
                let el = dist(a, b);
                tot_len += el;
                let mid = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
                if part_band.contains(mid) {
                    wall_len += el;
                }
            }
        }
        if tot_len > 1e-6 && wall_len / tot_len >= 0.52 {
            out.push(bay);
        }
    }
    Ok(out)
}

/// Find the widest open mouth of `piece` facing already-cleared space or air
/// whose interior probe (`mouth_pt + in_n * d/2`) actually enters `center`
/// (ignoring exterior wall slivers that point into solid part walls).
/// Returns `(inward_normal, mouth_center, mouth_width, perp_span)`.
fn find_open_mouth(
    piece: &Region,
    part: &Region,
    center: &Region,
    ras: &Raster,
    r: f64,
    diag: f64,
) -> Option<(Point2, Point2, f64, f64)> {
    let (lo, hi) = piece.bounds()?;
    let pc = Point2::new(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y));
    let mut best: Option<(f64, Point2, Point2)> = None;
    let probe_eps = (2.0 * ras.h).max(0.15);

    for l in piece.loops() {
        let pts = l.points();
        let n = pts.len();
        if n < 3 {
            continue;
        }
        let mut bins = [(0.0f64, Point2::new(0.0, 0.0), Point2::new(0.0, 0.0), 0.0f64); 8];
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let el = dist(a, b);
            if el < 1e-6 {
                continue;
            }
            let mid = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
            let (tx, ty) = ((b.x - a.x) / el, (b.y - a.y) / el);
            let out_n = if l.area() > 0.0 {
                Point2::new(ty, -tx)
            } else {
                Point2::new(-ty, tx)
            };
            let outside_pt = Point2::new(mid.x + out_n.x * probe_eps, mid.y + out_n.y * probe_eps);
            if !part.contains(outside_pt) && !ras.mat(outside_pt) {
                let in_n = Point2::new(-out_n.x, -out_n.y);
                let ang = in_n.y.atan2(in_n.x).rem_euclid(std::f64::consts::TAU);
                let bi = ((ang / std::f64::consts::FRAC_PI_4).round() as usize) % 8;
                bins[bi].0 += el;
                bins[bi].1.x += mid.x * el;
                bins[bi].1.y += mid.y * el;
                bins[bi].2.x += in_n.x * el;
                bins[bi].2.y += in_n.y * el;
                bins[bi].3 += el;
            }
        }
        for (tot, mp, np, wsum) in bins {
            if wsum <= 0.5 * r {
                continue;
            }
            let nl = np.x.hypot(np.y).max(1e-9);
            let in_n = Point2::new(np.x / nl, np.y / nl);
            let mpt = Point2::new(mp.x / wsum, mp.y / wsum);
            // Verify that advancing inward from `mpt` along `in_n` actually enters `center`
            // (not an exterior sliver whose inward normal points into a solid wall).
            let probe_in = Point2::new(mpt.x + in_n.x * r, mpt.y + in_n.y * r);
            if !center.contains(probe_in) {
                continue;
            }
            let to_c = Point2::new(pc.x - mpt.x, pc.y - mpt.y);
            let align = (to_c.x * in_n.x + to_c.y * in_n.y) / diag;
            let score = tot + 0.1 * align.max(0.0);
            if best.is_none_or(|(bs, _, _)| score > bs) {
                best = Some((score, in_n, mpt));
            }
        }
    }

    let (mouth_w, in_n, mpt) = best?;
    let t_perp = Point2::new(-in_n.y, in_n.x);
    let (mut pmin, mut pmax) = (f64::INFINITY, f64::NEG_INFINITY);
    for l in piece.loops() {
        for &p in l.points() {
            let proj = p.x * t_perp.x + p.y * t_perp.y;
            pmin = pmin.min(proj);
            pmax = pmax.max(proj);
        }
    }
    Some((in_n, mpt, mouth_w, (pmax - pmin).max(0.0)))
}

/// Feed scale for a pass based on proximity to detected thin features.
fn pass_feed_scale(pass: &[Point2], feats: &[ThinFeature], height_mm: f64, d: f64, policy: &ThinWallPolicy) -> f64 {
    if feats.is_empty() {
        return 1.0;
    }
    let mut scale = 1.0f64;
    for feat in feats {
        let thr = policy.threshold(height_mm, d, Some(feat.span_mm));
        let zone = (2.0 * thr).max(d);
        let near = pass.iter().any(|&p| {
            p.x >= feat.bounds.0.x - zone
                && p.x <= feat.bounds.1.x + zone
                && p.y >= feat.bounds.0.y - zone
                && p.y <= feat.bounds.1.y + zone
        });
        if near {
            let (_, fs) = policy.cut_scales(feat.thickness_mm, height_mm, d, Some(feat.span_mm));
            scale = scale.min(fs);
        }
    }
    scale
}

type JoinedPlan = (Vec<Vec<Point2>>, Vec<Option<Return>>, Vec<f64>, (f64, Point2));

/// Join passes with microlift returns (direct -> routed -> high -> late).
fn join_thin_passes(
    ras0: &Raster,
    passes: &[Vec<Point2>],
    scales: &[f64],
    center: &Region,
    (r, rim, step, bite, bound): (f64, f64, f64, f64, f64),
    climb: bool,
) -> JoinedPlan {
    let mut ras = ras0.clone();
    let mut swept = Swept::new(r);
    let mut links: Vec<Vec<Leg>> = Vec::new();
    let mut joins = Vec::with_capacity(passes.len());
    let mut out = Vec::with_capacity(passes.len());
    let mut out_scales = Vec::with_capacity(passes.len());
    let mut worst = (0.0f64, Point2::new(0.0, 0.0));

    let mut kept = Kept::default();
    for (k, pass) in passes.iter().enumerate() {
        kept.add_as(pass, k);
    }
    let mut hops = 0usize;
    let hop_cap = crate::machining2d::pocket_hsm::HOP_BUDGET + 4;
    for (k, pass) in passes.iter().enumerate() {
        let lead = synthetic_lead(pass, center, &ras, (r, rim, step, bite), climb);
        let mut piece = Piece { pts: pass.clone(), lead, tail: Vec::new(), fine: None };
        let from = k.checked_sub(1).and_then(|j| out.get(j)).and_then(|p: &Vec<Point2>| p.last()).copied();
        let join = match from {
            Some(a) if pass.len() >= 2 && hops <= hop_cap => {
                let law = LinkLaw { ras: &ras, center, links: &links, swept: &swept, r, rim, step, bite, orbit: (a, 0.0) };
                // First try CamCraft's own trochoidal microlift return law (`troch_plan::Law::ret`:
                // stock_clear(r - GRAZE - h), capsule_clear(r - GRAZE - h), landing peek <= bite,
                // lowest non-crossing lift in LIFTS) — links parallel trochoid arcs with 0 hops!
                troch_return(&ras, center, a, pass[0], &links, r)
                    .or_else(|| law.find(a, &[], &piece, None))
                    .or_else(|| {
                        let map = free_map(&ras);
                        law.find(a, &[], &piece, Some(&map))
                            .or_else(|| routed_troch_return(&ras, &map, center, a, pass[0], &links, r))
                    })
                    .or_else(|| law.high(&piece))
                    .or_else(|| {
                        let mut trial = piece.clone();
                        let ret = law.late(a, &[], &mut trial)?;
                        if kept.crosses_but(&trial.pts, k)
                            || super::first_crossing(std::slice::from_ref(&trial.pts)).is_some()
                        {
                            return None;
                        }
                        // Never let a grown lead exceed the load bound!
                        let mut r_chk = ras.clone();
                        if r_chk.walk_until(&trial.pts, (r, rim, step), bound + 1e-9).0 > bound + 1e-9 {
                            return None;
                        }
                        kept.add_as(&trial.pts, k);
                        piece = trial;
                        Some(ret)
                    })
                    .map(|ret| (legs(a, &ret), ret))
            }
            _ => None,
        };
        if k > 0 && join.is_none() {
            hops += 1;
        }
        joins.push(join.map(|(lg, ret)| {
            links.push(lg);
            ret
        }));
        let wk = ras.walk(&piece.pts, r, rim, step);
        note_worst(&mut worst, wk);
        swept.cut(&piece.pts);
        out.push(piece.pts);
        out_scales.push(scales.get(k).copied().unwrap_or(1.0));
    }
    (out, joins, out_scales, worst)
}

/// CamCraft's trochoidal direct microlift return law (matching `troch_plan::Law::ret`
/// with `landing = false`): straight lifted chord inside `center`, capsule clear
/// within `r - GRAZE - h`, landing stock-clear within `r - GRAZE - h` (never
/// descends into uncut stock), at the lowest lift in `LIFTS` that crosses no
/// earlier return.
fn troch_return(
    ras: &Raster,
    center: &Region,
    a: Point2,
    b: Point2,
    links: &[Vec<Leg>],
    r: f64,
) -> Option<Return> {
    let rad = (r - GRAZE - ras.h).max(0.0);
    if !ras.stock_clear(b, rad) {
        return None;
    }
    let mut ret = Return { lift: LIFTS[0], high: false, up: Vec::new(), via: Vec::new(), down: vec![b] };
    let lg = legs(a, &ret);
    for l in &lg {
        if dist(l.0, l.1) >= 1e-9 && (!chord_clears(center, l.0, l.1) || !ras.capsule_clear(l.0, l.1, rad)) {
            return None;
        }
    }
    for lift in LIFTS {
        ret.lift = lift;
        if !crosses_any(&legs(a, &ret), links) {
            return Some(ret);
        }
    }
    None
}

/// Routed microlift return through cleared free-space (`super::route::route`)
/// for transitions around ribs, islands, or pocket corners where a straight
/// chord clips a wall or uncut stock.
fn routed_troch_return(
    ras: &Raster,
    clear: &[f64],
    center: &Region,
    a: Point2,
    b: Point2,
    links: &[Vec<Leg>],
    r: f64,
) -> Option<Return> {
    let rad = (r - GRAZE - ras.h).max(0.0);
    if !ras.stock_clear(b, rad) {
        return None;
    }
    let leg_ok = |u: Point2, v: Point2| {
        dist(u, v) < super::route::ZERO_LEG || (chord_clears(center, u, v) && ras.capsule_clear(u, v, rad))
    };
    let via = super::route::route(ras, clear, a, b, (rad, (a, 0.0), 0.0), &leg_ok)?;
    let mut ret = Return { lift: LIFTS[0], high: false, up: Vec::new(), via, down: vec![b] };
    for l in legs(a, &ret) {
        if dist(l.0, l.1) >= 1e-9 && (!chord_clears(center, l.0, l.1) || !ras.capsule_clear(l.0, l.1, rad)) {
            return None;
        }
    }
    for lift in LIFTS {
        ret.lift = lift;
        if !crosses_any(&legs(a, &ret), links) {
            return Some(ret);
        }
    }
    None
}

fn synthetic_lead(
    pass: &[Point2],
    center: &Region,
    ras: &Raster,
    (r, rim, step, bite): (f64, f64, f64, f64),
    climb: bool,
) -> Vec<Point2> {
    let (Some(&p0), Some(&p1)) = (pass.first(), pass.get(1)) else { return Vec::new() };
    let l = dist(p0, p1);
    if !l.is_finite() || l <= 1e-9 {
        return Vec::new();
    }
    let t = Point2::new((p1.x - p0.x) / l, (p1.y - p0.y) / l);
    let n = pass_normal(pass, 0, climb);
    for &raw in &[Point2::new(-t.x, -t.y), n, Point2::new(n.x - t.x, n.y - t.y)] {
        let dl = raw.x.hypot(raw.y).max(1e-9);
        let (dx, dy) = (raw.x / dl, raw.y / dl);
        for &mult in &[3.0, 1.5] {
            let run = mult * RAMP_RUN;
            let st = Point2::new(p0.x + dx * run, p0.y + dy * run);
            if center.contains(st) && chord_clears(center, st, p0) && ras.stock_clear(st, r) {
                let cand = densify(&[st, p0], RAMP_RUN / 4.0, false);
                if ras.peek(&cand, rim, step) <= bite {
                    return cand;
                }
            }
        }
    }
    let run = 3.0 * RAMP_RUN;
    for &raw in &[Point2::new(-t.x, -t.y), n] {
        let dl = raw.x.hypot(raw.y).max(1e-9);
        let st = Point2::new(p0.x + raw.x / dl * run, p0.y + raw.y / dl * run);
        if center.contains(st) && chord_clears(center, st, p0) {
            return densify(&[st, p0], RAMP_RUN / 4.0, false);
        }
    }
    Vec::new()
}

fn pass_normal(pts: &[Point2], i: usize, climb: bool) -> Point2 {
    let a = pts[i.saturating_sub(1)];
    let b = pts[(i + 1).min(pts.len().saturating_sub(1))];
    let (tx, ty) = (b.x - a.x, b.y - a.y);
    let l = tx.hypot(ty).max(1e-12);
    if climb { Point2::new(-ty / l, tx / l) } else { Point2::new(ty / l, -tx / l) }
}

fn nearest_idx(ring: &[Point2], p: Point2) -> usize {
    let n = ring.len().saturating_sub(1).max(1);
    (0..n).min_by(|&i, &j| dist(ring[i], p).total_cmp(&dist(ring[j], p))).unwrap_or(0)
}

fn ramp_onto(ring: &[Point2], from: Point2, gap: f64, climb: bool) -> Vec<Point2> {
    let at = nearest_idx(ring, from);
    let walk: Vec<Point2> = ring[at..].iter().chain(&ring[1..=at]).copied().collect();
    let total = len(&walk).max(1e-12);
    let mut acc = 0.0;
    let mut out = Vec::with_capacity(walk.len());
    for i in 0..walk.len() {
        if i > 0 {
            acc += dist(walk[i - 1], walk[i]);
        }
        let n = pass_normal(&walk, i, climb);
        let g = gap * (1.0 - acc / total);
        out.push(Point2::new(walk[i].x + n.x * g, walk[i].y + n.y * g));
    }
    out
}

fn note_worst(worst: &mut (f64, Point2), w: (f64, Point2)) {
    if w.0 > worst.0 {
        *worst = w;
    }
}
