//! The read-only values of the 2D Pocket's operation graph (#7534, the
//! maintainer's order "the egui nodes needs to hold the actual data that
//! goes into each node"): one short text for each value that a node of the
//! graph reads from the operation (boundary selection, heights, tool,
//! passes, load limit, links, entry and leads). Each text is made from the
//! stored operation only: no geometry is resolved here, so a still frame
//! computes nothing derived. A value that is not finite reads "invalid",
//! never a number. Lengths show in the document's unit.
//! Provenance: our own formatting of our own operation parameters; no
//! vendor material.

use flecs_ecs::prelude::World;

use super::{FeatureSel, Height, SrcRef};
use crate::model;
use crate::schema::Operation;
use crate::units::{Unit, to_display};

/// A number with up to `places` decimals (at least one, zeros trimmed), or
/// "invalid" when it is not finite.
#[must_use]
pub fn num_to(v: f64, places: usize) -> String {
    if !v.is_finite() {
        return "invalid".to_owned();
    }
    let s = format!("{v:.places$}");
    let s = if s.contains('.') { s.trim_end_matches('0').to_owned() } else { s };
    let s = if s.ends_with('.') { format!("{s}0") } else { s };
    if s == "-0.0" { "0.0".to_owned() } else { s }
}

/// [`num_to`] with three decimals: a ratio or an angle.
#[must_use]
pub fn num(v: f64) -> String {
    num_to(v, 3)
}

/// A stored length (mm) as the document's unit shows it, without the
/// suffix: three decimals in mm, four in inches.
#[must_use]
pub fn len(v_mm: f64, unit: Unit) -> String {
    let places = if unit == Unit::Inches { 4 } else { 3 };
    num_to(to_display(v_mm, unit), places)
}

/// A stored height: the Z of a fixed height, else its expression
/// ("model top +2.0"). Never resolved against geometry here.
#[must_use]
pub fn height(h: &Height, unit: Unit) -> String {
    if h.is_fixed() {
        return len(h.offset, unit);
    }
    let sign = if h.offset.is_finite() && h.offset < 0.0 { "" } else { "+" };
    format!("{} {sign}{}", h.reference, len(h.offset, unit))
}

/// The boundary selection: what the operation cuts inside.
#[must_use]
pub fn boundary(src: &SrcRef) -> String {
    match src {
        SrcRef::Stock => "stock outline".to_owned(),
        SrcRef::Entity(name) => format!("entity {name}"),
        SrcRef::Selection(picks) => {
            let chains = picks.iter().filter(|g| matches!(g.feature, FeatureSel::Chain(_))).count();
            let faces = picks.len().saturating_sub(chains);
            let mut owners: Vec<&str> = picks.iter().map(|g| g.entity.as_str()).collect();
            owners.sort_unstable();
            owners.dedup();
            let on = if owners.is_empty() { "nothing".to_owned() } else { owners.join(", ") };
            format!("{} pick(s) on {on} ({faces} face(s), {chains} chain(s))", picks.len())
        }
    }
}

/// The tool of the operation: its name, diameter, corner radius and
/// flutes, or why there is none.
#[must_use]
pub fn tool(world: &World, op: &Operation, unit: Unit) -> String {
    if op.tool.trim().is_empty() {
        return "none".to_owned();
    }
    let Some(t) = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e)) else {
        return format!("{} (not in the document)", op.tool);
    };
    let u = unit.suffix();
    let flutes = t.flutes.map(|f| format!(", {f} flutes")).unwrap_or_default();
    let corner = if t.corner_r.is_finite() && t.corner_r > 0.0 { format!(", corner R{} {u}", len(t.corner_r, unit)) } else { String::new() };
    format!("{} Ø{} {u}{corner}{flutes}", op.tool, len(t.diameter, unit))
}

/// An enum value as a lower-case word ("Zigzag" reads "zigzag").
#[must_use]
pub fn word(v: &impl core::fmt::Debug) -> String {
    format!("{v:?}").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::super::HeightReference;
    use super::*;

    #[test]
    fn numbers_are_short_and_never_nan() {
        assert_eq!(num(25.0), "25.0");
        assert_eq!(num(0.25), "0.25");
        assert_eq!(num(2.0 / 3.0), "0.667");
        assert_eq!(num(-0.0), "0.0");
        assert_eq!(num(f64::NAN), "invalid");
        assert_eq!(num(f64::INFINITY), "invalid");
        assert_eq!(len(25.4, Unit::Inches), "1.0");
        assert_eq!(len(f64::NEG_INFINITY, Unit::Millimeters), "invalid");
    }

    #[test]
    fn a_fixed_height_reads_its_z_and_another_its_expression() {
        let mm = Unit::Millimeters;
        assert_eq!(height(&Height::fixed(20.0), mm), "20.0");
        assert_eq!(height(&Height::of(HeightReference::TopOfModel, -1.5), mm), "model top -1.5");
        assert_eq!(height(&Height::of(HeightReference::TopOfStock, 2.0), mm), "stock top +2.0");
        assert_eq!(height(&Height::fixed(f64::NAN), mm), "invalid");
    }
}
