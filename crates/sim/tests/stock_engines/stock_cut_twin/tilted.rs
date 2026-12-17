//! The cut twin on tilted poses (#2628 S4): every tool of the twin, on
//! a 4/5-axis program of straight moves whose tool axis leans off +Z,
//! never removes more than the f64 field cut and lags it by at most
//! twice the chord margin; an upright stamp cuts bit for bit as no
//! stamp.
//! Provenance: this codebase's own f64 field cut as the reference.
//! Gate map: covers camcraft_sim::stock_sim::cut_twin.
use super::*;

/// `m` with the tool axis `a` (not unit: the engines normalize it).
fn posed(m: Move, a: [f64; 3]) -> Move {
    Move { axis: Some(a), ..m }
}

/// The program of `program()` on four poses: a 30 degree lean in Y, a
/// compound A/B lean, a lean of 60 degrees toward -X, and one that is
/// a hair off +Z (the near-upright projection) - plus a rapid.
pub(super) fn tilted_program() -> Vec<Move> {
    let leans = [[0.0, 0.5, 0.866], [0.35, -0.3, 0.89], [-0.866, 0.0, 0.5], [1e-4, -2e-4, 1.0]];
    let mut out = Vec::new();
    for (n, m) in program().into_iter().enumerate() {
        out.push(if m.kind == MoveKind::Rapid { m } else { posed(m, leans[n % leans.len()]) });
    }
    // a lean along the move and one across it, on the same level feed
    out.push(posed(feed(p(3.0, 9.0, 6.0), p(13.0, 9.0, 6.0)), [0.6, 0.0, 0.8]));
    out.push(posed(feed(p(3.0, 6.0, 6.5), p(13.0, 6.0, 6.5)), [0.0, -0.6, 0.8]));
    out
}

/// The tilt margin of the twin: TWIN_TILT_ULPS (16) more epsilons of
/// the tile scale on top of the upright margin; twice it with room.
const TILT_SLACK: f32 = 48.0 * f32::EPSILON * 64.0;

#[test]
fn every_twin_never_removes_more_than_the_f64_cut_of_a_tilted_program() {
    let moves = tilted_program();
    for tool in [BALL, FLAT, TAPER, DRILL, BULL, SHANKED] {
        parity_on(tool, &moves, TILT_SLACK);
    }
}

#[test]
fn a_steep_lean_on_a_plunge_and_a_ramp_keeps_the_law() {
    // the axis nearly level: the flank sweeps sideways through the block
    let moves = [
        posed(feed(p(8.0, 8.0, 9.0), p(8.0, 8.0, 4.0)), [0.97, 0.0, 0.243]),
        posed(feed(p(2.0, 3.0, 7.0), p(14.0, 12.0, 3.0)), [0.0, 0.9, 0.436]),
        posed(feed(p(4.0, 13.0, 6.0), p(12.0, 3.0, 6.0)), [-0.7, -0.7, 0.14]),
    ];
    for tool in [BALL, FLAT, TAPER, DRILL, BULL, SHANKED] {
        parity_on(tool, &moves, TILT_SLACK);
    }
}

#[test]
fn an_upright_stamp_cuts_bit_for_bit_as_no_stamp() {
    let (_, meta) = block();
    let plain = program();
    let stamped: Vec<Move> = plain.iter().map(|m| posed(*m, [0.0, 0.0, 2.0])).collect();
    for tool in [BALL, FLAT, TAPER, DRILL, BULL, SHANKED] {
        let a = twin_cut(&plain, &tool, &meta).expect("the plain cut");
        let b = twin_cut(&stamped, &tool, &meta).expect("the stamped cut");
        let same = a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits());
        assert!(same, "{tool:?}: an upright stamp changed the cut");
    }
}
