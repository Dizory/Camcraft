//! #6543: which lead angles (`KAPR`) an insert shape can give. Our own
//! rule from textbook cutting-edge geometry: the cutting corner turns the
//! tool through the corner angle, so the end edge clears the work only
//! while the lead angle plus the largest corner angle of the shape is at
//! most 180 degrees. No vendor source or file consulted.

use crate::insert_codes::InsertShape;
use crate::insert_iso1832::InsertSpec;
use crate::milling_cutter::{MillingError, max_corner};

/// Refuse a lead angle `kapr_deg` that the insert `ins` cannot give, by
/// the cutter `name`. A round insert has no lead angle and takes none.
pub fn check_lead_angle(name: &str, kapr_deg: f64, ins: &InsertSpec) -> Result<(), MillingError> {
    let refuse = |why: String| {
        Err(MillingError::LeadAngleUnsupported {
            name: name.to_owned(),
            deg: kapr_deg,
            insert: ins.to_string(),
            why,
        })
    };
    if !kapr_deg.is_finite() {
        return Err(MillingError::NonFinite { name: name.to_owned(), what: "cutting edge angle", value: kapr_deg });
    }
    if !(kapr_deg > 0.0 && kapr_deg <= 90.0) {
        return Err(MillingError::BadLeadAngle { name: name.to_owned(), deg: kapr_deg });
    }
    if ins.shape == InsertShape::R {
        return refuse("a round insert has no lead angle".to_owned());
    }
    let corner = max_corner(ins.shape);
    if kapr_deg + corner > 180.0 {
        return refuse(format!(
            "its {corner} degree corner and that lead angle add up to more than 180 degrees, so the end edge would rub the work"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indexable_catalog::starter_inserts;

    fn insert(id: &str) -> InsertSpec {
        let all = starter_inserts().expect("starter inserts");
        all.iter()
            .find(|i| i.component.id() == id)
            .and_then(|i| i.component.insert().cloned())
            .unwrap_or_else(|| panic!("no insert {id}"))
    }

    #[test]
    fn each_arm_of_the_lead_angle_rule_refuses_by_name() {
        let se = insert("builtin:insert:SEHT120408");
        let wn = insert("builtin:insert:WNMU060408");
        let rp = insert("builtin:insert:RPMT1204M0-AL");
        assert!(check_lead_angle("C", 45.0, &se).is_ok());
        assert!(check_lead_angle("C", 90.0, &se).is_ok());
        assert!(check_lead_angle("C", 20.0, &wn).is_ok(), "20 + 160 is exactly 180");
        for k in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(matches!(check_lead_angle("C", k, &se), Err(MillingError::NonFinite { .. })), "{k}");
        }
        for k in [0.0, -1.0, 90.0001, 1e300] {
            assert!(matches!(check_lead_angle("C", k, &se), Err(MillingError::BadLeadAngle { .. })), "{k}");
        }
        assert!(matches!(check_lead_angle("C", 45.0, &rp), Err(MillingError::LeadAngleUnsupported { .. })));
        let e = check_lead_angle("C", 20.001, &wn).expect_err("20.001 + 160 is over 180");
        assert!(matches!(e, MillingError::LeadAngleUnsupported { .. }), "{e}");
        assert!(e.to_string().contains("'C'"), "{e}");
    }
}
