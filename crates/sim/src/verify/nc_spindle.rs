//! Feeds, plunges and arcs judged against the stock still standing (#7966).
//! Provenance: the column probe of the rapid check in this module. A hit
//! is a move whose flute meets stock that the earlier moves have not cut.

use super::{
    PROGRAM_STATIONS, RapidProbe, RapidStockOut, StationBudget, StockRapidSection, cut,
    first_non_upright, rapid_probe,
};
use crate::cl::MoveKind;
use crate::stock_sim::{Dexel, POSED_REFUSAL, StockError, check_ops};
use crate::verify::Warning;

pub(super) fn check(
    dex: &mut Dexel,
    sections: &[StockRapidSection<'_>],
    tol: f64,
    z_tol: f64,
) -> Result<RapidStockOut, StockError> {
    let ops: Vec<_> = sections.iter().map(|s| s.op).collect();
    check_ops(&ops)?;
    for (i, op) in ops.iter().enumerate() {
        if let Some(k) = first_non_upright(op.moves) {
            return Err(StockError::Invalid(format!(
                "op {i} move {k}: {POSED_REFUSAL}"
            )));
        }
    }

    let chord_tol = (dex.cell * 0.25).max(1e-9);
    let mut budget = StationBudget {
        left: PROGRAM_STATIONS,
        spent: false,
    };
    let mut warnings = Vec::new();
    let mut spindle_hits = Vec::new();
    let mut spindle_unjudged = Vec::new();
    for (sec_idx, section) in sections.iter().enumerate() {
        let moves = section.op.moves;
        let mut pending_start = 0usize;
        let mut warns = Vec::new();
        for (i, m) in moves.iter().enumerate() {
            if m.kind != MoveKind::Rapid {
                if section.watch_spindle {
                    let mut local = StationBudget {
                        left: PROGRAM_STATIONS,
                        spent: false,
                    };
                    let mut probe = rapid_probe(dex, m, &section.cutter, tol, z_tol, &mut local);
                    if probe == RapidProbe::Hit && pending_start < i {
                        cut(dex, section, &moves[pending_start..i], chord_tol);
                        pending_start = i;
                        local = StationBudget {
                            left: PROGRAM_STATIONS,
                            spent: false,
                        };
                        probe = rapid_probe(dex, m, &section.cutter, tol, z_tol, &mut local);
                    }
                    match probe {
                        RapidProbe::Hit => spindle_hits.push((sec_idx, i)),
                        RapidProbe::NotJudged => spindle_unjudged.push((sec_idx, i)),
                        RapidProbe::Clear => {}
                    }
                }
                continue;
            }
            if budget.spent {
                warns.push(Warning::RapidNotJudged { at: i });
                continue;
            }
            let mut probe = rapid_probe(dex, m, &section.cutter, tol, z_tol, &mut budget);
            if probe == RapidProbe::Hit && pending_start < i {
                cut(dex, section, &moves[pending_start..i], chord_tol);
                pending_start = i + 1;
                probe = rapid_probe(dex, m, &section.cutter, tol, z_tol, &mut budget);
            } else if pending_start == i {
                pending_start = i + 1;
            }
            match probe {
                RapidProbe::Clear => {}
                RapidProbe::Hit => warns.push(Warning::RapidInStock { at: i }),
                RapidProbe::NotJudged => warns.push(Warning::RapidNotJudged { at: i }),
            }
            if budget.left == 0 || probe == RapidProbe::NotJudged {
                budget.spent = true;
            }
        }
        if pending_start < moves.len() {
            cut(dex, section, &moves[pending_start..], chord_tol);
        }
        if !warns.is_empty() {
            warnings.push((sec_idx, warns));
        }
    }
    Ok(RapidStockOut {
        warnings,
        spindle_hits,
        spindle_unjudged,
    })
}
