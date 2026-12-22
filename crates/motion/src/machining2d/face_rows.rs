//! The stepping ladder of the facing rows and its pass budget (#691),
//! split from `face` (400-line law), and the reach law of a pass spacing:
//! the widest step that leaves no band between two passes (#8127).
//!
//! Provenance: our own; a plain arithmetic ladder, and the flat of a
//! bull-nose is its diameter less two corner radii (plain cutter
//! geometry). No vendor material consulted.

use super::face::FaceParams;
use super::gen_error::GenError;
use super::pocket::MIN_STEP;
use crate::geo2d::Region;

/// Refuses a pass spacing `step` wider than the `reach` one pass clears:
/// a band of material would stand between the passes. The one law of the
/// 2D Pocket and the Face; `whose` says what sets the reach. The stated
/// limit is rounded down, so the number in the text is always accepted.
pub(super) fn within_reach(what: &str, step: f64, reach: f64, whose: &str) -> Result<(), GenError> {
    if step <= reach + 1e-9 {
        return Ok(());
    }
    let most = (reach * 1e3 + 1e-6).floor() * 1e-3;
    Err(GenError::Invalid(format!(
        "{what} {step:.3} mm leaves bands the tool cannot reach (at most {most:.3} mm for {whose})"
    )))
}

/// The widest Face stepover a tool clears: the width that its bottom cuts
/// at the face itself (#8127). A square end mill clears its diameter. A
/// bull-nose clears its flat, the diameter less two corner radii; past it
/// each pair of rows leaves a ridge up to the corner radius high.
#[must_use]
pub fn face_stepover_limit(tool_diameter: f64, corner_r: f64) -> f64 {
    (tool_diameter - 2.0 * corner_r.max(0.0)).max(0.0)
}

/// Refuses by name a Face stepover wider than its tool clears (#8127).
/// Only rows side by side can leave a band: a face that takes one centred
/// row reads no stepover and passes. `corner_r` is the tool's tip corner
/// radius, which [`FaceParams`] does not carry; `face` itself asks with 0,
/// the diameter bound that holds for every tool.
pub fn face_stepover_clears(region: &Region, p: &FaceParams, corner_r: f64) -> Result<(), GenError> {
    p.validate()?;
    let Some((lo, hi)) = region.bounds() else {
        return Ok(()); // the facing law refuses an empty footprint by name
    };
    rows_clear(face_rows(lo.y, hi.y, p)?.len(), p, corner_r)
}

/// [`face_stepover_clears`] for a face of `rows` rows.
pub(super) fn rows_clear(rows: usize, p: &FaceParams, corner_r: f64) -> Result<(), GenError> {
    if rows < 2 {
        return Ok(());
    }
    let limit = face_stepover_limit(p.tool_diameter, corner_r);
    if limit < MIN_STEP {
        return Err(GenError::Invalid(format!(
            "stepover {:.3} mm leaves ridges between the rows: the {corner_r:.3} mm corner radius leaves the {:.3} mm tool no flat to face with - use a flat end mill, or a bull-nose with a smaller corner radius",
            p.stepover, p.tool_diameter
        )));
    }
    if corner_r > 0.0 {
        let whose = format!("this tool, the flat inside its {corner_r:.3} mm corner radius");
        return within_reach("stepover", p.stepover, limit, &whose);
    }
    within_reach("stepover", p.stepover, limit, "this tool")
}

/// The Y of each row of a face over `lo..hi`, low to high.
pub(super) fn face_rows(lo: f64, hi: f64, p: &FaceParams) -> Result<Vec<f64>, GenError> {
    // One centred pass that covers the widened band is the plain centre row.
    let [o0, o1] = if hi - lo + p.edge_over[0] + p.edge_over[1] > p.tool_diameter { p.edge_over } else { [0.0; 2] };
    band(lo - o0, hi + o1, p.tool_diameter * 0.5, p.stepover)
}

/// Row centers banding [a + r, b - r]: start at the low edge's coverage
/// center, stride by `step`, and always end exactly at the high edge's
/// coverage center (a stride that would overshoot is replaced by that
/// snap; a band thinner than one tool diameter gets the single center
/// row). Never empty, never unsorted.
pub(super) fn band(a: f64, b: f64, r: f64, step: f64) -> Result<Vec<f64>, GenError> {
    let (first, last) = (a + r, b - r);
    let span = last - first;
    if span <= 0.0 {
        return Ok(vec![(a + b) * 0.5]);
    }
    pass_budget("stepover", span, step)?;
    let tol = span * 1e-9;
    let mut ys = vec![first];
    let mut y = first;
    while y + step < last - tol {
        y += step;
        ys.push(y);
    }
    if last - *ys.last().unwrap_or(&first) > tol {
        ys.push(last);
    }
    Ok(ys)
}

/// Most passes (rows or levels) one stepping ladder may lay (#691). A
/// step so small it would need more is refused by name before a single
/// entry is allocated: a 1e-9 mm stepover once asked for ~10^10 rows and
/// aborted the process on the failed allocation.
pub const MAX_PASSES: f64 = 100_000.0;

/// Refuses a `step` that would ladder `span` in more than [`MAX_PASSES`]
/// passes, or that cannot advance the coordinate at all (not finite, not
/// positive, or below the span's float resolution, where `y + step == y`
/// and the ladder would never end).
pub(super) fn pass_budget(what: &str, span: f64, step: f64) -> Result<(), GenError> {
    let n = span / step;
    let stalls = span + step == span;
    if !(step.is_finite() && step > 0.0) || !n.is_finite() || n > MAX_PASSES || stalls {
        return Err(GenError::Invalid(format!(
            "{what} {step} mm over {span:.3} mm needs more than {MAX_PASSES} passes - raise the {what}"
        )));
    }
    Ok(())
}
