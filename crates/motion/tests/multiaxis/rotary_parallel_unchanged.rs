//! #7472: with no stepdown, Rotary Parallel's moves and notes are those
//! of `main` before the stepdown, bit for bit. The stepdown moved the
//! kind's laid plan and its world exit (link, pose, notes) into
//! `rotary::laid` and the grown-ball params into a helper; each case
//! below is the FNV-1a digest of the program's `Debug` text, recorded on
//! the base `main` (e1ccb8036) before that move.
//!
//! Provenance: our own fixtures; FNV-1a is a public-domain hash.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::finishing3d::{Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{axis, rotary_parallel_leave, AxisControl, RadialHeights};

/// A solid of revolution about +x from `(rho, x)` stations.
fn revolved(meridian: &[(f64, f64)], n: usize) -> Vec<Triangle> {
    let v = |j: usize, r: f64, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / n as f64;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut t = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, xa), (rb, xb)) = (seg[0], seg[1]);
        for j in 0..n {
            let (a1, a2, b1, b2) = (v(j, ra, xa), v(j + 1, ra, xa), v(j, rb, xb), v(j + 1, rb, xb));
            if ra <= 1e-12 {
                t.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                t.push(Triangle::new(a1, a2, b2));
            } else {
                t.push(Triangle::new(a1, a2, b2));
                t.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    t
}

fn finish() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: Some(1.0),
        tool_diameter: 4.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        top_z: 7.0,
        bottom_z: -7.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// FNV-1a, 64 bit, over the program's moves and notes as `Debug` text.
fn digest(path: &Toolpath) -> u64 {
    let text = format!("{:?}|{:?}", path.moves, path.notes);
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn case(stock: Option<&[Triangle]>, p: &Finish3DParams, c: &AxisControl, s: f64) -> u64 {
    let bar = revolved(&[(0.0, 0.0), (6.0, 0.0), (6.0, 4.0), (4.0, 6.0), (4.0, 12.0), (0.0, 12.0)], 48);
    let ax = axis::fit(&bar).expect("the laid bar's axis");
    let path = rotary_parallel_leave(&bar, stock, None, ax, p, c, RadialHeights::default(), s).expect("one pass plans");
    digest(&path)
}

#[test]
fn with_no_stepdown_the_moves_are_those_of_main() {
    let p = finish();
    let quiet = AxisControl::default();
    let lag = AxisControl { lag_deg: 3.0, ..AxisControl::default() };
    let blank = revolved(&[(0.0, 0.0), (8.0, 0.0), (8.0, 12.0), (0.0, 12.0)], 48);
    let ramp = Finish3DParams { entry_ramp: true, ..p };
    let got = [
        case(None, &p, &quiet, 0.0),
        case(Some(&blank), &p, &quiet, 0.0),
        case(Some(&blank), &p, &quiet, 0.3),
        case(Some(&blank), &p, &lag, 0.3),
        case(Some(&blank), &ramp, &quiet, 0.0),
    ];
    let want: [u64; 5] = [0x298f_c30e_04b8_ea93, 0x298f_c30e_04b8_ea93, 0x4ac8_96b9_89fb_f0bb, 0xa2b5_dca4_8d0a_630b, 0x0065_4701_c658_e1bc];
    assert_eq!(got, want, "digests: {got:#x?}");
}
