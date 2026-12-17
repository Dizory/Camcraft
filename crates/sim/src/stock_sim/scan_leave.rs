//! The envelope verdict of a ball program that keeps a radial allowance
//! (#7409: Rotary Parallel, Rotary Flow, Rotary Guided). A ball of radius
//! `r` on the part offset by `leave` is a ball of radius `r + leave` on
//! the part itself, so the scan rolls the grown ball on the bare mesh,
//! its centres the stream's tips lifted by the REAL `r` along each pose.
//! The gouge then reads the ball inside the allowance, and the rest the
//! ground above the offset skin: the allowance itself is neither.
//!
//! Provenance: the offset-surface / grown-ball equivalence of a ball end
//! mill from public CAM literature; our own composition over `scan`.

use super::kernel::StockError;
use super::scan::{envelope_scan_lift, EnvelopeReport};
use super::scan_hidden::ScanBudget;
use crate::cl::Move;
use crate::geometry::Triangle;

/// `envelope_scan_with_stock` against the part grown by `leave` mm. A
/// non-finite or negative `leave` is refused; 0 is that scan, bit for bit.
pub fn envelope_scan_leave(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    moves: &[Move],
    r: f64,
    leave: f64,
    tol: f64,
) -> Result<EnvelopeReport, StockError> {
    if !(leave.is_finite() && leave >= 0.0) {
        return Err(StockError::Invalid(format!("envelope allowance {leave} is not finite and 0 or more")));
    }
    envelope_scan_lift(facets, moves, r + leave, tol, r, ScanBudget::SHIPPED, (None, 0.0), stock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::MoveKind;
    use crate::geometry::Point3;

    /// A flat plate at z 0 and one upright ball pass whose tip stands
    /// `h` over it (its centre `h + r`).
    fn pass(h: f64) -> (Vec<Triangle>, Vec<Move>) {
        let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
        let plate = vec![Triangle::new(p(-20.0, -20.0), p(20.0, -20.0), p(20.0, 20.0)), Triangle::new(p(-20.0, -20.0), p(20.0, 20.0), p(-20.0, 20.0))];
        let (a, b) = (Point3::new(-10.0, 0.0, h), Point3::new(10.0, 0.0, h));
        (plate, vec![Move::new(MoveKind::Feed, a, b, Some(500.0))])
    }

    #[test]
    fn a_ball_inside_the_allowance_is_a_gouge_of_the_op_and_not_of_the_bare_part() {
        let (plate, moves) = pass(0.2);
        let bare = crate::stock_sim::envelope_scan_with_stock(&plate, None, &moves, 3.0, 0.05).expect("bare scan");
        assert!(bare.gouge_mm <= 1e-9, "the bare part is clear: {}", bare.gouge_mm);
        let kept = envelope_scan_leave(&plate, None, &moves, 3.0, 0.5, 0.05).expect("leave scan");
        assert!((kept.gouge_mm - 0.3).abs() < 1e-6, "the ball stands 0.3 mm inside the 0.5 mm allowance: {}", kept.gouge_mm);
        let (plate, moves) = pass(0.5);
        let held = envelope_scan_leave(&plate, None, &moves, 3.0, 0.5, 0.05).expect("leave scan");
        assert!(held.gouge_mm <= 1e-9, "a ball on the offset skin is clear: {}", held.gouge_mm);
    }

    #[test]
    fn zero_is_the_bare_scan_and_a_negative_allowance_is_refused() {
        let (plate, moves) = pass(0.0);
        let bare = crate::stock_sim::envelope_scan_with_stock(&plate, None, &moves, 3.0, 0.05).expect("bare scan");
        let zero = envelope_scan_leave(&plate, None, &moves, 3.0, 0.0, 0.05).expect("zero scan");
        assert_eq!((bare.gouge_mm, bare.rest_mm), (zero.gouge_mm, zero.rest_mm));
        assert!(envelope_scan_leave(&plate, None, &moves, 3.0, -0.1, 0.05).is_err());
        assert!(envelope_scan_leave(&plate, None, &moves, 3.0, f64::NAN, 0.05).is_err());
    }
}
