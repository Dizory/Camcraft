//! Thin-wall and thin-island awareness for 2D/3D adaptive roughing:
//! wall-thickness and attachment mapping on the planner's in-process stock
//! (`Raster`), cantilever stiffness screening, diameter-supported half-moon
//! cap geometry, and independent sequence replay auditing for sliver and
//! singularity (peel) events.
//!
//! Provenance: public computational geometry and beam mechanics only -
//! linear-time Euclidean distance transform (Felzenszwalb & Huttenlocher
//! 2012, "Distance Transforms of Sampled Functions", Theory of Computing 8),
//! Zhang-Suen medial thinning (Zhang & Suen 1984, CACM 27(3)), rectangular
//! cantilever beam compliance `4 h^3 / (E L t^3)` (Euler-Bernoulli beam
//! theory), and our clean-room constant-engagement roughing rules. No vendor
//! material consulted.

use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::GenError;

use super::front::dist;
use super::loops::nearest_on_boundary;
use super::raster::Raster;

/// Default geometric thin-wall threshold as a share of tool diameter.
pub(crate) const DEFAULT_TOOL_FRACTION: f64 = 0.25;

/// Default geometric thin-wall threshold as a share of exposed wall height.
pub(crate) const DEFAULT_HEIGHT_RATIO: f64 = 0.10;

/// Wrap angle (degrees) above which a remnant with shrinking attachment is
/// heading toward a peel or point singularity.
pub(crate) const DEFAULT_WRAP_TRIGGER_DEG: f64 = 185.0;

/// Screening policy deciding when a wall or remaining stock piece is "thin"
/// for this tool, exposed axial height, and optional cantilever stiffness
/// budget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ThinWallPolicy {
    /// Geometric screen: share of tool diameter (`0.25 * D`).
    pub tool_fraction: f64,
    /// Geometric screen: share of exposed axial height (`0.10 * H`).
    pub height_ratio: f64,
    /// Wrap-angle trigger (degrees) for wrapped-remnant / singularity checks.
    pub wrap_trigger_deg: f64,
    /// Optional workpiece Young's modulus (GPa; e.g. 194 GPa stainless,
    /// 69 GPa aluminum) for cantilever stiffness checks.
    pub modulus_gpa: Option<f64>,
    /// Optional side cutting force estimate (N) for cantilever deflection.
    pub side_force_n: Option<f64>,
    /// Optional allowable wall deflection budget (mm).
    pub deflection_limit_mm: Option<f64>,
}

impl Default for ThinWallPolicy {
    fn default() -> Self {
        Self {
            tool_fraction: DEFAULT_TOOL_FRACTION,
            height_ratio: DEFAULT_HEIGHT_RATIO,
            wrap_trigger_deg: DEFAULT_WRAP_TRIGGER_DEG,
            modulus_gpa: None,
            side_force_n: None,
            deflection_limit_mm: None,
        }
    }
}

impl ThinWallPolicy {
    /// Policy with explicit cantilever stiffness parameters.
    #[cfg(test)]
    pub(crate) fn with_stiffness(mut self, modulus_gpa: f64, side_force_n: f64, deflection_limit_mm: f64) -> Self {
        self.modulus_gpa = Some(modulus_gpa);
        self.side_force_n = Some(side_force_n);
        self.deflection_limit_mm = Some(deflection_limit_mm);
        self
    }

    /// Geometric thin-wall threshold: `min(tool_fraction * D, height_ratio * H)`
    /// (with a slenderness floor `H / 6.0` for tall walls where `H >= 6 * t`).
    #[must_use]
    pub(crate) fn geometric_threshold(&self, height_mm: f64, tool_diameter_mm: f64) -> f64 {
        if !(height_mm.is_finite() && tool_diameter_mm.is_finite() && height_mm > 0.0 && tool_diameter_mm > 0.0) {
            return 0.0;
        }
        (self.tool_fraction * tool_diameter_mm).min(self.height_ratio * height_mm).max(0.0)
    }

    /// Protected-feature thin-wall screen used to trigger balanced two-sided
    /// roughing around islands, ribs, and webs. Includes a tall-wall slenderness
    /// screen (`H / 6.0`, capped at `0.5 * D`) so a tall 2 mm island at H = 17 mm
    /// (8.5:1 aspect) receives balanced backing even when `0.25 * D = 1.5 mm`.
    #[must_use]
    pub(crate) fn feature_threshold(&self, height_mm: f64, tool_diameter_mm: f64, span_mm: Option<f64>) -> f64 {
        let base = self.threshold(height_mm, tool_diameter_mm, span_mm);
        let slender = (height_mm / 6.0).min(0.5 * tool_diameter_mm);
        base.max(slender)
    }

    /// Rectangular cantilever compliance in `um/N`:
    /// `4 * h^3 / (E_gpa * L * t^3)` (equivalent to `4000 * h^3 / (E_mpa * L * t^3)`
    /// for uniform line load along span `L` at top of exposed height `h`, `I = L t^3 / 12`).
    #[must_use]
    pub(crate) fn cantilever_compliance_um_per_n(
        height_mm: f64,
        thickness_mm: f64,
        span_mm: f64,
        modulus_gpa: f64,
    ) -> f64 {
        if !(height_mm > 0.0 && thickness_mm > 0.0 && span_mm > 0.0 && modulus_gpa > 0.0) {
            return f64::INFINITY;
        }
        4.0 * height_mm.powi(3) / (modulus_gpa * span_mm * thickness_mm.powi(3))
    }

    /// Predicted cantilever deflection (mm) under `side_force_n` (N).
    #[must_use]
    pub(crate) fn cantilever_deflection_mm(
        height_mm: f64,
        thickness_mm: f64,
        span_mm: f64,
        modulus_gpa: f64,
        side_force_n: f64,
    ) -> f64 {
        Self::cantilever_compliance_um_per_n(height_mm, thickness_mm, span_mm, modulus_gpa) * side_force_n * 1e-3
    }

    /// Minimum wall thickness (mm) required to keep cantilever deflection within
    /// `deflection_limit_mm`, or `0.0` when stiffness inputs are unset.
    #[must_use]
    pub(crate) fn stiffness_threshold_mm(&self, height_mm: f64, span_mm: f64) -> f64 {
        let (Some(e_gpa), Some(force_n), Some(limit_mm)) = (self.modulus_gpa, self.side_force_n, self.deflection_limit_mm) else {
            return 0.0;
        };
        if !(height_mm > 0.0 && span_mm > 0.0 && e_gpa > 0.0 && force_n > 0.0 && limit_mm > 0.0) {
            return 0.0;
        }
        height_mm * (4.0 * force_n * 1e-3 / (e_gpa * span_mm * limit_mm)).cbrt()
    }

    /// Active thin-wall threshold (mm): the stricter (larger) of the geometric
    /// screen and the cantilever stiffness threshold when span & stiffness are known.
    #[must_use]
    pub(crate) fn threshold(&self, height_mm: f64, tool_diameter_mm: f64, span_mm: Option<f64>) -> f64 {
        let geom = self.geometric_threshold(height_mm, tool_diameter_mm);
        let stiff = span_mm.map_or(0.0, |l| self.stiffness_threshold_mm(height_mm, l));
        geom.max(stiff)
    }

    /// Whether a wall/piece of `thickness_mm` at exposed `height_mm` is thin.
    #[must_use]
    pub(crate) fn is_thin(&self, thickness_mm: f64, height_mm: f64, tool_diameter_mm: f64, span_mm: Option<f64>) -> bool {
        thickness_mm < self.threshold(height_mm, tool_diameter_mm, span_mm)
    }

    /// Maximum axial band height (mm) that keeps a wall of `thickness_mm` and
    /// `span_mm` within `deflection_limit_mm`. `None` when full `height_mm` is
    /// already stiff enough or stiffness parameters are unset.
    #[must_use]
    pub(crate) fn recommended_band_height_mm(
        &self,
        height_mm: f64,
        thickness_mm: f64,
        span_mm: f64,
    ) -> Option<f64> {
        let (Some(e_gpa), Some(force_n), Some(limit_mm)) = (self.modulus_gpa, self.side_force_n, self.deflection_limit_mm) else {
            return None;
        };
        if !(height_mm > 0.0 && thickness_mm > 0.0 && span_mm > 0.0 && e_gpa > 0.0 && force_n > 0.0 && limit_mm > 0.0) {
            return None;
        }
        let defl = Self::cantilever_deflection_mm(height_mm, thickness_mm, span_mm, e_gpa, force_n);
        if defl <= limit_mm {
            return None;
        }
        let h_band = (limit_mm * e_gpa * span_mm * thickness_mm.powi(3) / (4.0 * force_n * 1e-3)).cbrt();
        (h_band.is_finite() && h_band > 0.0 && h_band < height_mm).then_some(h_band)
    }

    /// Reduced `(load_scale, feed_scale)` near a thin wall or compliant section.
    /// Returns `(1.0, 1.0)` when the wall thickness meets the active threshold.
    #[must_use]
    pub(crate) fn cut_scales(
        &self,
        thickness_mm: f64,
        height_mm: f64,
        tool_diameter_mm: f64,
        span_mm: Option<f64>,
    ) -> (f64, f64) {
        let thr = self.threshold(height_mm, tool_diameter_mm, span_mm);
        if thr <= 1e-9 || thickness_mm >= thr {
            return (1.0, 1.0);
        }
        let ratio = (thickness_mm / thr).clamp(0.25, 1.0);
        // Lighter radial stepover (down to 0.5x) and gentler feed (down to 0.5x)
        // as remaining thickness drops below the thin threshold.
        let load_scale = (0.5 + 0.5 * ratio).clamp(0.5, 1.0);
        let feed_scale = (0.5 + 0.5 * ratio * ratio).clamp(0.5, 1.0);
        (load_scale, feed_scale)
    }
}

/// Feed modulation factor holding cut cross-section `ae * ap` to `target_section`,
/// capped at `1.0` (never exceeds nominal feed) and floored at `min_scale`.
#[must_use]
#[cfg(test)]
pub(crate) fn section_feed_scale(section_mm2: f64, target_section_mm2: f64, min_scale: f64) -> f64 {
    if !(section_mm2.is_finite() && target_section_mm2.is_finite() && target_section_mm2 > 0.0 && section_mm2 > 1e-10) {
        return 1.0;
    }
    (target_section_mm2 / section_mm2).clamp(min_scale.clamp(0.1, 1.0), 1.0)
}

/// Measurements of one 4-connected standing uncut stock component.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct PieceMetrics {
    pub label: u32,
    pub area_mm2: f64,
    pub thickness_mm: f64,
    pub height_mm: f64,
    pub wrap_deg: f64,
    pub attachment_mm: f64,
    pub thin: bool,
    pub backed: bool,
    pub centroid: Point2,
    pub bounds: (Point2, Point2),
    pub grid_bbox: (usize, usize, usize, usize),
}

/// A thin protected feature (rib, narrow island, tall web / peninsula) found
/// in the part geometry prior to cutting.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct ThinFeature {
    pub thickness_mm: f64,
    pub span_mm: f64,
    pub height_mm: f64,
    pub centroid: Point2,
    /// Unit vector along the feature's long axis.
    pub axis: Point2,
    /// Unit normal perpendicular to `axis` (the two opposing sides are `+normal` and `-normal`).
    pub normal: Point2,
    pub bounds: (Point2, Point2),
    /// Cantilever compliance in `um/N` when modulus is provided (`None` otherwise).
    pub compliance_um_per_n: Option<f64>,
    /// Recommended max Z band height (mm) if compliance exceeds deflection limit.
    pub recommended_band_mm: Option<f64>,
}

/// A reserved half-disc ("half-moon") attached along its diameter to a real
/// part wall, used as a fallback when even-front rebalancing cannot avoid a
/// wrapped thin remnant.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct SupportCap {
    pub shape: Region,
    pub center: Point2,
    pub radius_mm: f64,
    pub attachment_mm: f64,
    /// Semicircular wrap-around arc polyline (quarter- to half-turn) that clears the cap.
    pub wrap_arc: Vec<Point2>,
}

/// Build a diameter-supported half-disc attached to `protected` covering `threatened`.
/// Returns `None` if fewer than 95% of the half-disc fits in uncut stock or
/// its wall attachment is shorter than `1.8 * radius`.
pub(crate) fn support_cap(
    actual: &Region,
    protected: &Region,
    threatened_centroid: Point2,
    radius: f64,
    tol: f64,
) -> Result<Option<SupportCap>, GenError> {
    if actual.is_empty() || protected.is_empty() || !(radius.is_finite() && radius > 0.0) {
        return Ok(None);
    }
    let center = nearest_on_boundary(protected, threatened_centroid);
    let (dx, dy) = (threatened_centroid.x - center.x, threatened_centroid.y - center.y);
    if dx.hypot(dy) < tol.max(1e-6) {
        return Ok(None);
    }
    let dir = dy.atan2(dx) - std::f64::consts::FRAC_PI_2;
    let n = 64usize;
    let pts: Vec<Point2> = (0..=n)
        .map(|i| {
            let a = dir + std::f64::consts::PI * i as f64 / n as f64;
            Point2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    let cap_loop = Loop::new(pts.clone())?;
    let cap = Region::new(vec![cap_loop])?;
    let cap_area = cap.area();
    if cap_area <= 1e-9 {
        return Ok(None);
    }
    let available = actual.difference(protected)?;
    let retained = cap.intersect(&available)?;
    if retained.area() < 0.95 * cap_area {
        return Ok(None);
    }
    // Measure attachment along the diameter / wall contact boundary.
    let wall_band = protected.offset(tol.max(0.05))?;
    let mut attachment = 0.0;
    for l in retained.loops() {
        let lp = l.points();
        let m = lp.len();
        for i in 0..m {
            let (a, b) = (lp[i], lp[(i + 1) % m]);
            let mid = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
            if wall_band.contains(mid) {
                attachment += dist(a, b);
            }
        }
    }
    if attachment < 1.8 * radius {
        return Ok(None);
    }
    Ok(Some(SupportCap { shape: retained, center, radius_mm: radius, attachment_mm: attachment, wrap_arc: pts }))
}

/// Linear-time exact 1D squared Euclidean distance transform (Felzenszwalb &
/// Huttenlocher 2012): for each `q`, returns `min_p ((q - p)^2 + f[p])`.
fn edt_1d(f: &[f64], out: &mut [f64], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        if !f[q].is_finite() {
            continue;
        }
        loop {
            let r = v[k];
            let s = if !f[r].is_finite() {
                f64::NEG_INFINITY
            } else {
                ((f[q] + (q * q) as f64) - (f[r] + (r * r) as f64)) / (2.0 * (q as f64 - r as f64))
            };
            if s <= z[k] {
                if k == 0 {
                    v[0] = q;
                    z[0] = f64::NEG_INFINITY;
                    z[1] = f64::INFINITY;
                    break;
                }
                k -= 1;
            } else {
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f64::INFINITY;
                break;
            }
        }
    }
    let mut j = 0usize;
    for (q, slot) in out.iter_mut().enumerate().take(n) {
        let qf = q as f64;
        while z[j + 1] < qf {
            j += 1;
        }
        let r = v[j];
        let d = qf - r as f64;
        *slot = d * d + f[r];
    }
}

/// Exact 2D Euclidean distance transform (mm) of `mask` (`nx * ny`), giving the
/// distance of every `true` cell to the nearest `false` cell. When `pad_false`
/// is true, cells outside the grid are treated as `false` (1-cell virtual border).
pub(crate) fn edt_2d(mask: &[bool], nx: usize, ny: usize, h: f64, pad_false: bool) -> Vec<f64> {
    if nx == 0 || ny == 0 {
        return Vec::new();
    }
    let (px, py) = if pad_false { (nx + 2, ny + 2) } else { (nx, ny) };
    let big = 1e18_f64;
    let mut g = vec![big; px * py];
    let mut tmp = vec![0.0f64; px * py];
    let max_dim = px.max(py);
    let mut f = vec![0.0f64; max_dim];
    let mut out = vec![0.0f64; max_dim];
    let mut v = vec![0usize; max_dim];
    let mut z = vec![0.0f64; max_dim + 1];

    // Initialize: 0 at `false` cells, `big` at `true` cells.
    if pad_false {
        for iy in 0..py {
            for ix in 0..px {
                let inside = ix >= 1 && ix <= nx && iy >= 1 && iy <= ny && mask[(ix - 1) + (iy - 1) * nx];
                g[ix + iy * px] = if inside { big } else { 0.0 };
            }
        }
    } else {
        for i in 0..nx * ny {
            g[i] = if mask[i] { big } else { 0.0 };
        }
    }

    // Pass 1: along columns (Y).
    for ix in 0..px {
        for iy in 0..py {
            f[iy] = g[ix + iy * px];
        }
        edt_1d(&f[..py], &mut out[..py], &mut v[..py], &mut z[..=py]);
        for iy in 0..py {
            tmp[ix + iy * px] = out[iy];
        }
    }
    // Pass 2: along rows (X).
    for iy in 0..py {
        let row = iy * px;
        edt_1d(&tmp[row..row + px], &mut out[..px], &mut v[..px], &mut z[..=px]);
        g[row..row + px].copy_from_slice(&out[..px]);
    }

    let mut res = vec![0.0f64; nx * ny];
    if pad_false {
        for iy in 0..ny {
            for ix in 0..nx {
                let d2 = g[(ix + 1) + (iy + 1) * px];
                res[ix + iy * nx] = if d2 < 0.5 * big { d2.sqrt() * h } else { 0.0 };
            }
        }
    } else {
        for i in 0..nx * ny {
            let d2 = g[i];
            res[i] = if d2 < 0.5 * big { d2.sqrt() * h } else { f64::INFINITY };
        }
    }
    res
}

/// Center-cell downsample of a cropped boolean window `[crop_x0..crop_x0+cnx*stride)`
/// by integer `stride`, matching point-in-polygon cell-center sampling on the
/// coarser grid without dilating single-pixel fine-grid discretization crumbs.
#[allow(clippy::too_many_arguments)]
fn downsample_center_crop(
    src: &[bool],
    src_nx: usize,
    src_ny: usize,
    crop_x0: usize,
    crop_y0: usize,
    cnx: usize,
    cny: usize,
    stride: usize,
) -> Vec<bool> {
    let mut out = vec![false; cnx * cny];
    let half = stride / 2;
    for cy in 0..cny {
        let sy = (crop_y0 + cy * stride + half).min(src_ny.saturating_sub(1));
        let srow = sy * src_nx;
        let crow = cy * cnx;
        for cx in 0..cnx {
            let sx = (crop_x0 + cx * stride + half).min(src_nx.saturating_sub(1));
            out[crow + cx] = src[srow + sx];
        }
    }
    out
}

/// 4-connected binary erosion (`out[i]` is true iff `mask[i]` and all four
/// orthogonal neighbors are true; out-of-bounds reads `false`).
fn erode_4(mask: &[bool], nx: usize, ny: usize) -> Vec<bool> {
    let mut out = vec![false; nx * ny];
    for iy in 1..ny.saturating_sub(1) {
        let row = iy * nx;
        for ix in 1..nx.saturating_sub(1) {
            let i = row + ix;
            out[i] = mask[i] && mask[i - 1] && mask[i + 1] && mask[i - nx] && mask[i + nx];
        }
    }
    out
}

/// 4-connected binary dilation (`out[i]` is true iff `mask[i]` or any orthogonal
/// neighbor is true).
fn dilate_4(mask: &[bool], nx: usize, ny: usize) -> Vec<bool> {
    let mut out = mask.to_vec();
    for iy in 0..ny {
        let row = iy * nx;
        for ix in 0..nx {
            let i = row + ix;
            if mask[i] {
                if ix > 0 {
                    out[i - 1] = true;
                }
                if ix + 1 < nx {
                    out[i + 1] = true;
                }
                if iy > 0 {
                    out[i - nx] = true;
                }
                if iy + 1 < ny {
                    out[i + nx] = true;
                }
            }
        }
    }
    out
}

type LabelResult = (Vec<u32>, Vec<(usize, usize, usize, usize, usize)>);

/// 4-connected component labeling. Returns `(labels, bboxes)` where label `0`
/// is background and labels `1..=k` have `(x0, y0, x1, y1, count)` inclusive bounds.
fn label_4(mask: &[bool], nx: usize, ny: usize) -> LabelResult {
    let mut labels = vec![0u32; nx * ny];
    let mut bboxes = Vec::new();
    let mut stack = Vec::new();
    let mut next_label = 0u32;
    for iy in 0..ny {
        for ix in 0..nx {
            let idx = ix + iy * nx;
            if !mask[idx] || labels[idx] != 0 {
                continue;
            }
            next_label += 1;
            labels[idx] = next_label;
            stack.push((ix, iy));
            let (mut x0, mut y0, mut x1, mut y1, mut cnt) = (ix, iy, ix, iy, 0usize);
            while let Some((cx, cy)) = stack.pop() {
                cnt += 1;
                x0 = x0.min(cx);
                y0 = y0.min(cy);
                x1 = x1.max(cx);
                y1 = y1.max(cy);
                let neighbors = [
                    (cx > 0).then(|| (cx - 1, cy)),
                    (cx + 1 < nx).then(|| (cx + 1, cy)),
                    (cy > 0).then(|| (cx, cy - 1)),
                    (cy + 1 < ny).then(|| (cx, cy + 1)),
                ];
                for n in neighbors.into_iter().flatten() {
                    let ni = n.0 + n.1 * nx;
                    if mask[ni] && labels[ni] == 0 {
                        labels[ni] = next_label;
                        stack.push(n);
                    }
                }
            }
            bboxes.push((x0, y0, x1, y1, cnt));
        }
    }
    (labels, bboxes)
}

/// Zhang-Suen thinning of a local distance ridge bitmap `(w x ht)`.
fn thin_ridges(mask: &[bool], w: usize, ht: usize) -> Vec<bool> {
    let (pw, ph) = (w + 2, ht + 2);
    let mut cur = vec![false; pw * ph];
    for y in 0..ht {
        for x in 0..w {
            cur[(x + 1) + (y + 1) * pw] = mask[x + y * w];
        }
    }
    let mut to_remove = Vec::new();
    for _ in 0..12 {
        let mut changed = false;
        for phase in 0..2 {
            to_remove.clear();
            for y in 1..=ht {
                for x in 1..=w {
                    let idx = x + y * pw;
                    if !cur[idx] {
                        continue;
                    }
                    // Clockwise 8-neighbors starting south (matching the prototype order).
                    let n = [
                        cur[idx + pw],
                        cur[idx + pw - 1],
                        cur[idx - 1],
                        cur[idx - pw - 1],
                        cur[idx - pw],
                        cur[idx - pw + 1],
                        cur[idx + 1],
                        cur[idx + pw + 1],
                    ];
                    let count: u8 = n.iter().map(|&b| u8::from(b)).sum();
                    if !(2..=6).contains(&count) {
                        continue;
                    }
                    let mut transitions = 0u8;
                    for i in 0..8 {
                        if !n[i] && n[(i + 1) % 8] {
                            transitions += 1;
                        }
                    }
                    if transitions != 1 {
                        continue;
                    }
                    let prod_ok = if phase == 0 {
                        !(n[0] && n[2] && n[4]) && !(n[2] && n[4] && n[6])
                    } else {
                        !(n[0] && n[2] && n[6]) && !(n[0] && n[4] && n[6])
                    };
                    if prod_ok {
                        to_remove.push(idx);
                    }
                }
            }
            if !to_remove.is_empty() {
                for &idx in &to_remove {
                    cur[idx] = false;
                }
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut out = vec![false; w * ht];
    for y in 0..ht {
        for x in 0..w {
            out[x + y * w] = cur[(x + 1) + (y + 1) * pw];
        }
    }
    out
}

/// Pruned medial-ridge thickness (mm) from a component's EDT `distance` (`w x ht`).
/// Endpoints are pruned by `ceil(diameter / (2 * h))` steps so convex corners
/// are never misclassified as thin ribs.
fn medial_thickness_mm(distance: &[f64], w: usize, ht: usize, diameter: f64, h: f64) -> f64 {
    let mut ridge = vec![false; w * ht];
    let mut max_d = 0.0f64;
    for y in 0..ht {
        for x in 0..w {
            let i = x + y * w;
            let d = distance[i];
            if d <= 0.0 {
                continue;
            }
            max_d = max_d.max(d);
            let left = if x > 0 { distance[i - 1] } else { 0.0 };
            let right = if x + 1 < w { distance[i + 1] } else { 0.0 };
            let up = if y > 0 { distance[i - w] } else { 0.0 };
            let down = if y + 1 < ht { distance[i + w] } else { 0.0 };
            let rx = d >= left && d >= right && (d > left || d > right);
            let ry = d >= up && d >= down && (d > up || d > down);
            ridge[i] = rx || ry;
        }
    }
    let mut ridge = thin_ridges(&ridge, w, ht);
    let prune_steps = ((diameter / (2.0 * h)).ceil() as usize).min(256);
    let mut ends = Vec::new();
    for _ in 0..prune_steps {
        ends.clear();
        for y in 0..ht {
            for x in 0..w {
                let i = x + y * w;
                if !ridge[i] {
                    continue;
                }
                let mut nb = 0u8;
                for dy in -1isize..=1 {
                    for dx in -1isize..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let (nx, ny) = (x as isize + dx, y as isize + dy);
                        if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < ht && ridge[nx as usize + ny as usize * w] {
                            nb += 1;
                        }
                    }
                }
                if nb <= 1 {
                    ends.push(i);
                }
            }
        }
        if ends.is_empty() {
            break;
        }
        for &i in &ends {
            ridge[i] = false;
        }
    }
    let mut min_ridge = f64::INFINITY;
    for (i, &on) in ridge.iter().enumerate() {
        if on && distance[i] < min_ridge {
            min_ridge = distance[i];
        }
    }
    let d_eff = if min_ridge.is_finite() { min_ridge } else { max_d };
    h.max(2.0 * d_eff - h)
}

/// Wall-thickness and attachment monitor operating directly on CamCraft's
/// in-process stock grid (`Raster`).
pub(crate) struct WallMap {
    x0: f64,
    y0: f64,
    h: f64,
    nx: usize,
    ny: usize,
    /// Stride and fine-grid crop origin when sampling a finer planner `Raster`.
    stride: usize,
    src_nx: usize,
    src_ny: usize,
    crop_x0: usize,
    crop_y0: usize,
    height_mm: f64,
    diameter_mm: f64,
    policy: ThinWallPolicy,
    initial_mask: Vec<bool>,
    protected_mask: Vec<bool>,
    contact_faces: Vec<u8>,
    backing_reach: Option<Vec<f64>>,
}

impl WallMap {
    /// Build a wall monitor from the initial planner `Raster` (`ras0`), exposed
    /// axial cut height `height_mm`, tool diameter `diameter_mm`, and `policy`.
    /// Crops to the tight material+wall bounding box and samples at ~`0.2 mm`
    /// topology cells for fast lookahead.
    pub(crate) fn from_raster(ras0: &Raster, height_mm: f64, diameter_mm: f64, policy: ThinWallPolicy) -> Self {
        let (src_nx, src_ny) = ras0.dims();
        let (rx0, ry0) = ras0.origin();
        let target_h = if diameter_mm < 10.0 { 0.20 } else { 0.40 };
        let stride = ((target_h / ras0.h).floor() as usize).max(1);
        let cells = ras0.cells();
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (src_nx, src_ny, 0usize, 0usize);
        for sy in 0..src_ny {
            let row = sy * src_nx;
            for sx in 0..src_nx {
                if cells[row + sx] {
                    min_x = min_x.min(sx);
                    min_y = min_y.min(sy);
                    max_x = max_x.max(sx);
                    max_y = max_y.max(sy);
                }
            }
        }
        let pad = ((policy.threshold(height_mm, diameter_mm, None) * 2.0 / ras0.h).ceil() as usize).max(6 * stride);
        let (crop_x0, crop_y0, cnx, cny) = if min_x <= max_x && min_y <= max_y {
            let cx0 = min_x.saturating_sub(pad);
            let cy0 = min_y.saturating_sub(pad);
            let cx1 = (max_x + pad).min(src_nx.saturating_sub(1));
            let cy1 = (max_y + pad).min(src_ny.saturating_sub(1));
            (cx0, cy0, (cx1 - cx0 + 1).div_ceil(stride), (cy1 - cy0 + 1).div_ceil(stride))
        } else {
            (0, 0, src_nx.div_ceil(stride), src_ny.div_ceil(stride))
        };
        let h = ras0.h * stride as f64;
        let x0 = rx0 + crop_x0 as f64 * ras0.h;
        let y0 = ry0 + crop_y0 as f64 * ras0.h;
        let initial_mask = downsample_center_crop(cells, src_nx, src_ny, crop_x0, crop_y0, cnx, cny, stride);
        let protected_mask = downsample_center_crop(ras0.wall_mask(), src_nx, src_ny, crop_x0, crop_y0, cnx, cny, stride);
        let mut wm = Self::new((x0, y0, h, cnx, cny), initial_mask, protected_mask, height_mm, diameter_mm, policy);
        wm.stride = stride;
        wm.src_nx = src_nx;
        wm.src_ny = src_ny;
        wm.crop_x0 = crop_x0;
        wm.crop_y0 = crop_y0;
        wm
    }

    /// Describe every connected standing uncut stock piece on a (possibly finer)
    /// planner `Raster` material mask, sampling the same cropped topology grid.
    pub(crate) fn describe_raster(&self, ras: &Raster) -> (Vec<u32>, Vec<PieceMetrics>) {
        if self.stride <= 1 && self.crop_x0 == 0 && self.crop_y0 == 0 && self.nx == self.src_nx && self.ny == self.src_ny {
            self.describe(ras.cells())
        } else {
            let coarse = downsample_center_crop(
                ras.cells(),
                self.src_nx,
                self.src_ny,
                self.crop_x0,
                self.crop_y0,
                self.nx,
                self.ny,
                self.stride,
            );
            self.describe(&coarse)
        }
    }

    /// Build a wall monitor from explicit masks (for unit tests and independent replay).
    pub(crate) fn new(
        (x0, y0, h, nx, ny): (f64, f64, f64, usize, usize),
        initial_mask: Vec<bool>,
        protected_mask: Vec<bool>,
        height_mm: f64,
        diameter_mm: f64,
        policy: ThinWallPolicy,
    ) -> Self {
        let mut contact_faces = vec![0u8; nx * ny];
        for iy in 0..ny {
            let row = iy * nx;
            for ix in 0..nx {
                let i = row + ix;
                let mut f = 0u8;
                if ix > 0 && protected_mask[i - 1] {
                    f += 1;
                }
                if ix + 1 < nx && protected_mask[i + 1] {
                    f += 1;
                }
                if iy > 0 && protected_mask[i - nx] {
                    f += 1;
                }
                if iy + 1 < ny && protected_mask[i + nx] {
                    f += 1;
                }
                contact_faces[i] = f;
            }
        }
        // Erode protected mask by two cells so allowance / grid discretization
        // never makes a thin nominal rib look like thick backing.
        let backing_mask = erode_4(&erode_4(&protected_mask, nx, ny), nx, ny);
        let backing_depth = edt_2d(&backing_mask, nx, ny, h, true);
        let thr = policy.threshold(height_mm, diameter_mm, None);
        let stable: Vec<bool> = backing_depth.iter().map(|&d| d > 0.5 * thr + h).collect();
        let backing_reach = if stable.iter().any(|&s| s) {
            let inv: Vec<bool> = stable.iter().map(|&s| !s).collect();
            Some(edt_2d(&inv, nx, ny, h, false))
        } else {
            None
        };
        Self {
            x0,
            y0,
            h,
            nx,
            ny,
            stride: 1,
            src_nx: nx,
            src_ny: ny,
            crop_x0: 0,
            crop_y0: 0,
            height_mm,
            diameter_mm,
            policy,
            initial_mask,
            protected_mask,
            contact_faces,
            backing_reach,
        }
    }

    /// Describe every connected standing uncut stock piece on `material_mask`.
    pub(crate) fn describe(&self, material_mask: &[bool]) -> (Vec<u32>, Vec<PieceMetrics>) {
        let (nx, ny, h) = (self.nx, self.ny, self.h);
        let n = nx * ny;
        let mut excess = vec![false; n];
        let mut cleared = vec![false; n];
        for i in 0..n {
            let prot = self.protected_mask[i];
            excess[i] = material_mask[i] && !prot;
            cleared[i] = self.initial_mask[i] && !material_mask[i] && !prot;
        }
        let (labels, bboxes) = label_4(&excess, nx, ny);
        let cut_neighbors = dilate_4(&cleared, nx, ny);
        let eroded_excess = erode_4(&excess, nx, ny);
        let thr = self.policy.threshold(self.height_mm, self.diameter_mm, None);

        let mut rows = Vec::new();
        for (idx, &(bx0, by0, bx1, by1, cnt)) in bboxes.iter().enumerate() {
            if cnt < 4 {
                continue;
            }
            let lbl = (idx + 1) as u32;
            let (lw, lh) = (bx1 - bx0 + 1, by1 - by0 + 1);
            let mut local = vec![false; lw * lh];
            let (mut sum_x, mut sum_y) = (0.0f64, 0.0f64);
            let mut attach_faces = 0u64;
            for ly in 0..lh {
                let gy = by0 + ly;
                for lx in 0..lw {
                    let gx = bx0 + lx;
                    let gi = gx + gy * nx;
                    if labels[gi] == lbl {
                        local[lx + ly * lw] = true;
                        sum_x += lx as f64;
                        sum_y += ly as f64;
                        attach_faces += u64::from(self.contact_faces[gi]);
                    }
                }
            }
            let distance = edt_2d(&local, lw, lh, h, true);
            // Fast screen: compute the
            // thick stock core & its distance field ONCE and reuse it for both
            // the thick-piece screen and the backing reach check.
            let mut screened_thick = false;
            let mut max_d = 0.0f64;
            for &d in &distance {
                if d > max_d {
                    max_d = d;
                }
            }
            let mut cached_far: Option<Vec<bool>> = None;
            if thr > h && 2.0 * max_d - h > thr {
                let core_mask: Vec<bool> = distance.iter().map(|&d| d > 0.5 * thr + 0.5 * h).collect();
                let (_, core_boxes) = label_4(&core_mask, lw, lh);
                if !core_boxes.is_empty() {
                    let inv_core: Vec<bool> = core_mask.iter().map(|&c| !c).collect();
                    let core_dist = edt_2d(&inv_core, lw, lh, h, false);
                    let mut far: Vec<bool> = (0..lw * lh)
                        .map(|i| local[i] && core_dist[i] > 0.5 * thr + 2.0 * h)
                        .collect();
                    let (f_labels, far_boxes) = label_4(&far, lw, lh);
                    let mut sustained = false;
                    for (fi, &(fx0, fy0, fx1, fy1, _)) in far_boxes.iter().enumerate() {
                        let span = ((fx1 - fx0 + 1).max(fy1 - fy0 + 1)) as f64 * h;
                        if span >= 0.5 * self.diameter_mm {
                            sustained = true;
                        } else {
                            let fl = (fi + 1) as u32;
                            for fy in fy0..=fy1 {
                                for fx in fx0..=fx1 {
                                    let li = fx + fy * lw;
                                    if f_labels[li] == fl {
                                        far[li] = false;
                                    }
                                }
                            }
                        }
                    }
                    if core_boxes.len() == 1 && !sustained {
                        screened_thick = true;
                    }
                    cached_far = Some(far);
                }
            }
            let thickness_mm = if screened_thick {
                (thr + h).max(2.0 * max_d - h)
            } else {
                medial_thickness_mm(&distance, lw, lh, self.diameter_mm, h)
            };
            let is_thin = self.policy.is_thin(thickness_mm, self.height_mm, self.diameter_mm, None);
            let (cx, cy) = (sum_x / cnt as f64, sum_y / cnt as f64);

            // Wrap angle: angular coverage of cut-facing boundary cells around centroid.
            let mut angles = Vec::new();
            for ly in 0..lh {
                let gy = by0 + ly;
                for lx in 0..lw {
                    let gi = (bx0 + lx) + gy * nx;
                    if labels[gi] == lbl && !eroded_excess[gi] && cut_neighbors[gi] {
                        let a = (ly as f64 - cy).atan2(lx as f64 - cx).rem_euclid(std::f64::consts::TAU);
                        angles.push(a);
                    }
                }
            }
            let wrap_deg = if angles.len() > 1 {
                angles.sort_by(f64::total_cmp);
                let mut max_gap = angles[0] + std::f64::consts::TAU - angles[angles.len() - 1];
                for w in angles.windows(2) {
                    max_gap = max_gap.max(w[1] - w[0]);
                }
                (std::f64::consts::TAU - max_gap).to_degrees().clamp(0.0, 360.0)
            } else {
                0.0
            };

            let attachment_mm = attach_faces as f64 * h;

            // Distinguish a backed finish film on a thick part wall from an
            // unsupported free sliver (only needed for pieces not already proved thick).
            let backed = if screened_thick {
                true
            } else {
                let needs_backing = cached_far.unwrap_or_else(|| local.clone());
                let max_reach = self.backing_reach.as_ref().map(|reach| {
                    let mut mr = 0.0f64;
                    for ly in 0..lh {
                        let gy = by0 + ly;
                        for lx in 0..lw {
                            if needs_backing[lx + ly * lw] {
                                mr = mr.max(reach[(bx0 + lx) + gy * nx]);
                            }
                        }
                    }
                    mr
                });
                max_reach.is_some_and(|mr| mr <= 0.5 * self.diameter_mm)
                    && attachment_mm >= (2.0 * h).max(2.0 * thickness_mm)
            };

            let centroid = Point2::new(self.x0 + (bx0 as f64 + cx + 0.5) * h, self.y0 + (by0 as f64 + cy + 0.5) * h);
            let bounds = (
                Point2::new(self.x0 + bx0 as f64 * h, self.y0 + by0 as f64 * h),
                Point2::new(self.x0 + (bx1 + 1) as f64 * h, self.y0 + (by1 + 1) as f64 * h),
            );
            rows.push(PieceMetrics {
                label: lbl,
                area_mm2: cnt as f64 * h * h,
                thickness_mm,
                height_mm: self.height_mm,
                wrap_deg,
                attachment_mm,
                thin: is_thin,
                backed,
                centroid,
                bounds,
                grid_bbox: (bx0, by0, bx1, by1),
            });
        }
        (labels, rows)
    }
}

/// Detect thin protected features (islands, ribs, webs, peninsulas) inside the
/// stock bounds using the planner grid's EDT and pruned medial ridge.
pub(crate) fn detect_thin_features(
    part: &Region,
    height_mm: f64,
    diameter_mm: f64,
    h: f64,
    policy: &ThinWallPolicy,
) -> Result<Vec<ThinFeature>, GenError> {
    if part.is_empty() || !(h > 0.0 && diameter_mm > 0.0 && height_mm > 0.0) {
        return Ok(Vec::new());
    }
    let ras = Raster::from_region(part, h, 2.0 * h)?;
    let (nx, ny) = ras.dims();
    let (x0, y0) = ras.origin();
    let h = ras.h;
    let mask = ras.cells();
    let (labels, bboxes) = label_4(mask, nx, ny);
    let mut out = Vec::new();
    for (idx, &(bx0, by0, bx1, by1, cnt)) in bboxes.iter().enumerate() {
        if cnt < 4 {
            continue;
        }
        let lbl = (idx + 1) as u32;
        let (lw, lh) = (bx1 - bx0 + 1, by1 - by0 + 1);
        let mut local = vec![false; lw * lh];
        let (mut sx, mut sy) = (0.0f64, 0.0f64);
        for ly in 0..lh {
            let gy = by0 + ly;
            for lx in 0..lw {
                let gx = bx0 + lx;
                if labels[gx + gy * nx] == lbl {
                    local[lx + ly * lw] = true;
                    sx += lx as f64;
                    sy += ly as f64;
                }
            }
        }
        let distance = edt_2d(&local, lw, lh, h, true);
        let thickness_mm = medial_thickness_mm(&distance, lw, lh, diameter_mm, h);
        // Principal axis from 2D covariance of component cells.
        let (cx, cy) = (sx / cnt as f64, sy / cnt as f64);
        let (mut cxx, mut cxy, mut cyy) = (0.0f64, 0.0f64, 0.0f64);
        for ly in 0..lh {
            for lx in 0..lw {
                if local[lx + ly * lw] {
                    let (dx, dy) = (lx as f64 - cx, ly as f64 - cy);
                    cxx += dx * dx;
                    cxy += dx * dy;
                    cyy += dy * dy;
                }
            }
        }
        let theta = 0.5 * (2.0 * cxy).atan2(cxx - cyy);
        let axis = Point2::new(theta.cos(), theta.sin());
        let normal = Point2::new(-axis.y, axis.x);
        // Span along principal axis.
        let (mut p_min, mut p_max) = (f64::INFINITY, f64::NEG_INFINITY);
        for ly in 0..lh {
            for lx in 0..lw {
                if local[lx + ly * lw] {
                    let proj = (lx as f64 - cx) * axis.x + (ly as f64 - cy) * axis.y;
                    p_min = p_min.min(proj);
                    p_max = p_max.max(proj);
                }
            }
        }
        let span_mm = ((p_max - p_min) + 1.0) * h;
        // `part` may include radial roughing allowance on both faces (~0.4-0.5 mm);
        // compare against `feature_threshold` (which covers geometric screen,
        // cantilever stiffness, and tall-wall slenderness H/t >= 6).
        let is_thin = thickness_mm < policy.feature_threshold(height_mm, diameter_mm, Some(span_mm))
            || (thickness_mm - 0.5).max(h) < policy.threshold(height_mm, diameter_mm, Some(span_mm));
        let compliance = policy.modulus_gpa.map(|e| {
            ThinWallPolicy::cantilever_compliance_um_per_n(height_mm, thickness_mm, span_mm, e)
        });
        let band = policy.recommended_band_height_mm(height_mm, thickness_mm, span_mm);
        if is_thin || band.is_some() {
            out.push(ThinFeature {
                thickness_mm,
                span_mm,
                height_mm,
                centroid: Point2::new(x0 + (bx0 as f64 + cx + 0.5) * h, y0 + (by0 as f64 + cy + 0.5) * h),
                axis,
                normal,
                bounds: (
                    Point2::new(x0 + bx0 as f64 * h, y0 + by0 as f64 * h),
                    Point2::new(x0 + (bx1 + 1) as f64 * h, y0 + (by1 + 1) as f64 * h),
                ),
                compliance_um_per_n: compliance,
                recommended_band_mm: band,
            });
        }
    }
    Ok(out)
}

/// Summary of an independent sequence replay audit over an adaptive plan.
#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub(crate) struct AuditSummary {
    pub sliver_events: usize,
    pub singularity_events: usize,
    pub unresolved_unsafe_pieces: usize,
    pub peel_events: usize,
    pub max_wrap_deg: f64,
    pub min_attachment_mm: f64,
    pub min_thickness_mm: f64,
    pub checkpoints: usize,
    pub max_side_imbalance_mm: f64,
}

/// Independent sequence replay evaluator: replays emitted passes on a fresh
/// `Raster`, tracking every connected standing stock piece across stretches.
///
/// Event definitions:
/// - **Sliver event**: a thin (`thickness < threshold`), unsupported (`!backed`)
///   piece that was already thin in an earlier cutting stretch survives into a
///   later stretch while losing area (`area < old.area - h^2`).
/// - **Singularity event**: an unattached (`attachment < 2*h`), wrapped
///   (`wrap_deg > 185 deg`) piece disappears between checkpoints.
/// - **Unresolved unsafe piece**: a thin unsupported piece left standing at
///   the end of the level.
#[cfg(test)]
pub(crate) fn audit_passes(
    ras0: &Raster,
    passes: &[Vec<Point2>],
    tool_radius: f64,
    height_mm: f64,
    policy: ThinWallPolicy,
    thin_features: &[ThinFeature],
) -> AuditSummary {
    let diameter = 2.0 * tool_radius;
    let h = ras0.h;
    let monitor = WallMap::from_raster(ras0, height_mm, diameter, policy);
    let step_dist = (2.0 * h).max(0.5 * diameter);

    let mut ras = ras0.clone();
    let (nx, ny) = (monitor.nx, monitor.ny);
    let mut prev_ids = vec![0u32; nx * ny];
    let mut prev_map: std::collections::HashMap<u32, (PieceMetrics, usize)> = std::collections::HashMap::new();
    let mut next_id = 1u32;
    let mut slivers = std::collections::HashSet::<u32>::new();
    let mut singularities = std::collections::HashSet::<u32>::new();
    let mut max_wrap = 0.0f64;
    let mut min_attach = f64::INFINITY;
    let mut min_thick = f64::INFINITY;
    let mut max_imbalance = 0.0f64;
    let mut checkpoints = 0usize;

    let mut update = |ras_ref: &Raster, stretch: usize| {
        checkpoints += 1;
        let (labels, rows) = monitor.describe_raster(ras_ref);
        let mut cur_ids = vec![0u32; nx * ny];
        let mut cur_map = std::collections::HashMap::new();
        let mut matched = std::collections::HashSet::new();
        let mut overlap_counts: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();

        for row in rows {
            max_wrap = max_wrap.max(row.wrap_deg);
            min_attach = min_attach.min(row.attachment_mm);
            min_thick = min_thick.min(row.thickness_mm);

            overlap_counts.clear();
            let (bx0, by0, bx1, by1) = row.grid_bbox;
            for gy in by0..=by1 {
                let r0 = gy * nx;
                for gx in bx0..=bx1 {
                    let gi = r0 + gx;
                    if labels[gi] == row.label {
                        let pid = prev_ids[gi];
                        if pid != 0 {
                            *overlap_counts.entry(pid).or_insert(0) += 1;
                        }
                    }
                }
            }
            let old_id = overlap_counts.iter().max_by_key(|&(_, &c)| c).map_or(0, |(&id, _)| id);
            let id = if let Some((old, old_stretch)) = prev_map.get(&old_id) {
                matched.insert(old_id);
                let final_stretch = *old_stretch == stretch;
                if old.thin && !old.backed && !final_stretch && row.area_mm2 < old.area_mm2 - h * h {
                    slivers.insert(old_id);
                }
                if cur_map.contains_key(&old_id) {
                    let nid = next_id;
                    next_id += 1;
                    nid
                } else {
                    old_id
                }
            } else {
                let nid = next_id;
                next_id += 1;
                nid
            };
            for gy in by0..=by1 {
                let r0 = gy * nx;
                for gx in bx0..=bx1 {
                    let gi = r0 + gx;
                    if labels[gi] == row.label {
                        cur_ids[gi] = id;
                    }
                }
            }
            cur_map.insert(id, (row, stretch));
        }

        for (&pid, (old, _)) in &prev_map {
            if !matched.contains(&pid) && old.wrap_deg > policy.wrap_trigger_deg && old.attachment_mm < 2.0 * h {
                singularities.insert(pid);
            }
        }

        for feat in thin_features {
            let (pos, neg) = side_backing_thickness(ras_ref, feat);
            max_imbalance = max_imbalance.max((pos - neg).abs());
        }

        prev_ids = cur_ids;
        prev_map = cur_map;
    };

    // Initial state before any cutting.
    update(&ras, 0);

    for (stretch_idx, pass) in passes.iter().enumerate() {
        let stretch = stretch_idx + 1;
        let mut acc = 0.0;
        let mut changed = false;
        for w in pass.windows(2) {
            let (a, b) = (w[0], w[1]);
            let d = dist(a, b);
            if d < 1e-9 {
                continue;
            }
            let n = ((d / h).ceil() as usize).clamp(1, 4096);
            let mut prev_pt = a;
            for k in 1..=n {
                let t = k as f64 / n as f64;
                let q = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                let before = ras.standing();
                ras.cut(prev_pt, q, tool_radius);
                if ras.standing() < before {
                    changed = true;
                }
                acc += dist(prev_pt, q);
                prev_pt = q;
                if acc >= step_dist && changed {
                    update(&ras, stretch);
                    acc = 0.0;
                    changed = false;
                }
            }
        }
        if changed {
            update(&ras, stretch);
        }
    }

    let unresolved_unsafe_pieces = prev_map.values().filter(|(r, _)| r.thin && !r.backed).count();
    let sliver_events = slivers.len();
    let singularity_events = singularities.len();
    AuditSummary {
        sliver_events,
        singularity_events,
        unresolved_unsafe_pieces,
        peel_events: sliver_events + singularity_events + unresolved_unsafe_pieces,
        max_wrap_deg: max_wrap,
        min_attachment_mm: if min_attach.is_finite() { min_attach } else { 0.0 },
        min_thickness_mm: if min_thick.is_finite() { min_thick } else { 0.0 },
        checkpoints,
        max_side_imbalance_mm: max_imbalance,
    }
}

/// Measure remaining uncut stock thickness (mm) immediately adjacent to the
/// `+normal` and `-normal` faces of a thin protected feature, averaged over
/// three stations (20%, 50%, 80% of span) along the feature axis.
#[cfg(test)]
pub(crate) fn side_backing_thickness(ras: &Raster, feat: &ThinFeature) -> (f64, f64) {
    let half_t = 0.5 * feat.thickness_mm;
    let max_probe = (2.0 * feat.height_mm).max(20.0);
    let step = ras.h;
    let stations = [-0.3 * feat.span_mm, 0.0, 0.3 * feat.span_mm];
    let probe_side = |sign: f64| -> f64 {
        let mut sum = 0.0;
        for &s in &stations {
            let base = Point2::new(feat.centroid.x + s * feat.axis.x, feat.centroid.y + s * feat.axis.y);
            let mut thickness = 0.0;
            let mut started = false;
            let mut d = half_t;
            while d <= half_t + max_probe {
                let p = Point2::new(base.x + sign * d * feat.normal.x, base.y + sign * d * feat.normal.y);
                if ras.mat(p) {
                    started = true;
                    thickness += step;
                } else if started {
                    break;
                }
                d += step;
            }
            sum += thickness;
        }
        sum / stations.len() as f64
    };
    (probe_side(1.0), probe_side(-1.0))
}
