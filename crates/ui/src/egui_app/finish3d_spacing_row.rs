//! The 3D Finish Parallel page's spacing source note (#6371): it says
//! whether the line spacing comes from the cusp height (no stepover
//! stated) or from the stated stepover (an override). The words and the
//! figure come from `finishing3d::line_spacing`, the rule the generator
//! spaces its lines by, so the note cannot name a source the path does
//! not use. Provenance: our own page code over the scallop law (public
//! cusp formula); no vendor material consulted.

use super::fields::*;
use camcraft_app::finishing3d::{FinishPattern, SpacingSource, line_spacing};

/// The note under the Stepover row; `None` for a pattern whose spacing
/// this note does not describe. `diameter` is the mounted tool's, if any.
pub(super) fn spacing_note(
    u: Unit,
    pattern: FinishPattern,
    stepover: Option<f64>,
    diameter: Option<f64>,
    cusp_height: f64,
) -> Option<String> {
    if pattern != FinishPattern::Parallel {
        return None;
    }
    let unit = if u == Unit::Millimeters { "mm" } else { "in" };
    let fmt = |v: f64| format!("{} {unit}", units::len(v, u, 3));
    // Flat ground (m_z 1): the model's slopes only make the lines closer.
    let r = diameter.map_or(0.0, |d| d * 0.5);
    let (source, value) = line_spacing(stepover, r, cusp_height, 1.0);
    Some(match source {
        SpacingSource::Override => {
            format!("Spacing: your stepover, {}. The cusp height does not set it.", fmt(value))
        }
        SpacingSource::CuspHeight if value > 0.0 => format!(
            "Spacing: from the cusp height {} by the scallop law, {} on flat ground and closer on slopes.",
            fmt(cusp_height),
            fmt(value)
        ),
        SpacingSource::CuspHeight => {
            "Spacing: from the cusp height. It has no value now: the tool or the cusp height is not valid, and the operation is refused.".to_string()
        }
    })
}

/// Draws the note under the Stepover row: (pattern, stepover, tool
/// diameter, cusp height).
pub(super) fn show(ui: &mut Ui, u: Unit, (pattern, stepover, diameter, cusp): (FinishPattern, Option<f64>, Option<f64>, f64)) {
    if let Some(n) = spacing_note(u, pattern, stepover, diameter, cusp) {
        consequence(ui, &n);
    }
}
