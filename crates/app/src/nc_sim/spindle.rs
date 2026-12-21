//! A cut made while the spindle is stopped (#7966).
//! Provenance: `ParsedSection::spindle_dir` is the parser's `M3` / `M4` / `M5`
//! state. A touch probe measures and removes no stock, so it stays exempt.

use camcraft_gcode::SpindleDir;

use crate::stock_sim::{Dexel, SimOp};
use crate::tools::ToolKind;
use crate::verify::StockRapidSection;

use super::checks;
use super::{NcFinding, NcFindingKind, Prepared};

/// Whether a cut with this tool and spindle state is a finding.
fn watched(kind: ToolKind, dir: SpindleDir) -> bool {
    dir == SpindleDir::Off && kind != ToolKind::Probe
}

/// Rapid warnings, stopped-spindle findings, and notes for probes that did not finish.
type Judged = (Vec<(usize, Vec<crate::verify::Warning>)>, Vec<NcFinding>, Vec<String>);

/// Cut `dex` in program order. Return the rapid warnings, one finding for
/// each NC line that cuts stock with the spindle stopped, and a note for
/// each move whose probe did not finish.
pub(super) fn judge(dex: &mut Dexel, prep: &Prepared<'_>, tol: f64) -> Result<Judged, String> {
    let sections: Vec<StockRapidSection<'_>> = prep
        .planned
        .iter()
        .zip(&prep.sections)
        .map(|(p, s)| StockRapidSection {
            op: SimOp {
                moves: &p.moves,
                radius: p.radius,
                ball: p.ball,
                cone: p.cone,
                corner: p.corner,
            },
            cutter: checks::judged_cutter(s.tool),
            watch_spindle: watched(s.tool.tool.kind, s.src.spindle_dir),
        })
        .collect();
    let run = crate::verify::simulate_stock_and_spindle(dex, &sections, tol, checks::Z_TOL)
        .map_err(|e| e.to_string())?;
    let mut findings = Vec::new();
    let mut seen = Vec::new();
    for (sec_idx, at) in run.spindle_hits {
        let src = prep.sections[sec_idx].src;
        let line = src.move_lines.get(at).copied().unwrap_or(0);
        if !seen.contains(&(src.index, line)) {
            seen.push((src.index, line));
            findings.push(NcFinding {
                line,
                section: src.index,
                kind: NcFindingKind::SpindleStopped,
                message: format!("line {line}: the spindle is stopped while the tool cuts stock"),
            });
        }
    }
    let mut notes = Vec::new();
    for (sec_idx, at) in run.spindle_unjudged {
        let src = prep.sections[sec_idx].src;
        let line = src.move_lines.get(at).copied().unwrap_or(0);
        notes.push(format!(
            "line {line}: the spindle state is not judged (the move is longer than the probe)"
        ));
    }
    Ok((run.warnings, findings, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_touch_probe_is_exempt_and_a_stopped_end_mill_is_not() {
        assert!(!watched(ToolKind::Probe, SpindleDir::Off));
        assert!(watched(ToolKind::EndMill, SpindleDir::Off));
        assert!(!watched(ToolKind::EndMill, SpindleDir::Cw));
        assert!(!watched(ToolKind::EndMill, SpindleDir::Ccw));
    }
}
