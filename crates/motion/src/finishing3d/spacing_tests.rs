//! #6371: the one rule for a raster pass's line spacing, and the
//! generator reading it. Fixture: a hand-made flat plate. Provenance:
//! our own pins over the scallop law (public cusp formula).

use crate::cl::MoveKind;
use crate::geometry::{Point3, Triangle};

use super::params::{line_spacing, scallop_stepover, Finish3DParams, FinishPattern, GapLink, SpacingSource};

#[test]
fn a_stated_stepover_is_an_override_and_the_cusp_height_is_not_read() {
    let (src, v) = line_spacing(Some(1.5), 3.0, 0.05, 0.5);
    assert_eq!(src, SpacingSource::Override);
    assert_eq!(v, 1.5, "the stated value is used as it is");
    // The cusp height does not change an override.
    assert_eq!(line_spacing(Some(1.5), 3.0, 0.5, 0.5).1, 1.5);
}

#[test]
fn no_stepover_reads_the_cusp_height_by_the_scallop_law() {
    let (src, v) = line_spacing(None, 3.0, 0.05, 1.0);
    assert_eq!(src, SpacingSource::CuspHeight);
    assert_eq!(v, scallop_stepover(3.0, 0.05));
    let (_, on_slope) = line_spacing(None, 3.0, 0.05, 0.5);
    assert_eq!(on_slope, v * 0.5, "the slope's cosine scales the derived spacing");
}

#[test]
fn hostile_inputs_give_zero_spacing_that_the_generator_refuses() {
    for (r, tol) in [(0.0, 0.05), (3.0, 0.0), (f64::NAN, 0.05), (3.0, f64::INFINITY), (-1.0, 0.05)] {
        let (src, v) = line_spacing(None, r, tol, 1.0);
        assert_eq!(src, SpacingSource::CuspHeight);
        assert_eq!(v, 0.0, "r {r} tol {tol} collapses to zero");
    }
}

fn plate() -> Vec<Triangle> {
    let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
    vec![
        Triangle::new(p(-10.0, -10.0), p(10.0, -10.0), p(10.0, 10.0)),
        Triangle::new(p(-10.0, -10.0), p(10.0, 10.0), p(-10.0, 10.0)),
    ]
}

/// The generator's pass spacing is the number the rule returns: the
/// median Y step between the feed lines of a Parallel pass.
fn line_gap(stepover: Option<f64>, tol: f64) -> f64 {
    let p = Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Parallel,
        stepover,
        tool_diameter: 6.0,
        tolerance: tol,
        chord_tolerance: None,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 5.0,
        bottom_z: -5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    };
    let path = super::parallel(&plate(), &p).expect("a flat plate cuts");
    let mut ys: Vec<f64> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.y).collect();
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // The rim rows add lines at the plate edge; the middle gap is the spacing.
    let mut gaps: Vec<f64> = ys.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_by(f64::total_cmp);
    gaps[gaps.len() / 2]
}

/// The pass fits whole lines across the plate, so the gap may be a
/// little under the figure and never over it.
fn near(gap: f64, figure: f64) -> bool {
    gap <= figure + 1e-3 && gap >= figure * 0.85
}

#[test]
fn the_generator_spaces_its_lines_by_the_rule() {
    let derived = line_spacing(None, 3.0, 0.05, 1.0).1;
    let auto = line_gap(None, 0.05);
    assert!(near(auto, derived), "auto {auto} vs {derived}");
    let stated = line_gap(Some(1.5), 0.05);
    assert!(near(stated, 1.5), "override {stated}");
    // The cusp height moves the auto spacing and not the override.
    assert!(line_gap(None, 0.02) < auto, "a lower cusp height packs the lines closer");
    assert!(near(line_gap(Some(1.5), 0.02), 1.5), "the override ignores the cusp height");
}
