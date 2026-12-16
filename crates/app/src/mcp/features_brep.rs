//! The `edge_source` of each chain row of `list_features` (#6594 S3a):
//! the exact B-rep line and circle edges the chain lies on, each with the
//! gap budget a ride on it would take, or `mesh` with the reason the chain
//! stays the mesh polyline. A readout only: no operation reads it yet.
//! Provenance: our own read-only view over `camcraft_geometry::brep_edge_match`;
//! no vendor material consulted.

use camcraft_geometry::brep_edge_match::{ChainEdges, chain_edges};
use camcraft_geometry::brep_faces::{BrepFaces, EdgeCurve};
use serde_json::{Value, json};

use crate::script::fnum;

/// The reason of a model without a face table (a mesh-only model, or a
/// table that does not tile the model's facets).
pub(super) const NO_TABLE: &str = "the model holds no B-rep face table";

/// The source of the chain `pts` (the model's own frame, a closed chain
/// without its closing point).
pub(super) fn view(table: Option<&BrepFaces>, pts: &[[f64; 3]], closed: bool) -> Value {
    let Some(table) = table else {
        return json!({ "source": "mesh", "why": NO_TABLE });
    };
    match chain_edges(table, pts, closed) {
        ChainEdges::Mesh { why } => json!({ "source": "mesh", "why": why }),
        ChainEdges::Exact { edges } => {
            let rows: Vec<Value> = edges
                .iter()
                .filter_map(|&id| table.edge(id).map(|e| (id, e)))
                .map(|(id, e)| {
                    let curve = match e.curve {
                        EdgeCurve::Line { .. } => "line",
                        EdgeCurve::Circle { .. } => "circle",
                        EdgeCurve::Other | EdgeCurve::Unread => "other",
                    };
                    // O4: the measured gap is the budget; without one the
                    // stated tolerance stands in, and the readout says so.
                    let (budget, basis) = match e.gap_mm {
                        Some(g) => (g, "measured_gap"),
                        None => (e.tolerance, "stated_tolerance"),
                    };
                    json!({ "edge": id, "curve": curve, "budget_mm": fnum(budget), "budget_basis": basis })
                })
                .collect();
            json!({ "source": "brep_edge", "edges": rows })
        }
    }
}

/// How many of the chain rows take each source.
pub(super) fn tally(rows: &[Value]) -> Value {
    let n = |s: &str| rows.iter().filter(|r| r["edge_source"]["source"] == s).count();
    json!({ "brep_edge": n("brep_edge"), "mesh": n("mesh") })
}

#[cfg(test)]
mod tests {
    use super::*;
    use camcraft_geometry::brep_faces::{BodyKind, BodySpan, BrepEdge};
    use camcraft_geometry::face_ranges::FacetRange;

    #[test]
    fn an_edge_with_no_measured_gap_shows_the_stated_tolerance_as_its_budget() {
        let (a, b) = ([0.0; 3], [10.0, 0.0, 0.0]);
        let edge = |gap| BrepEdge { curve: EdgeCurve::Line { a, b }, faces: vec![0], seam: false, tolerance: 0.01, gap_mm: gap, ends: [a, b] };
        let table = |gap| BrepFaces {
            ranges: vec![FacetRange { start: 0, end: 0, face: 0 }],
            faces: Vec::new(),
            edges: vec![edge(gap)],
            bodies: vec![BodySpan { kind: BodyKind::Solid, facets: 0..0, faces: 0..0, edges: 0..1 }],
            chord_mm: 0.01,
        };
        let v = view(Some(&table(None)), &[a, b], false);
        assert_eq!(v, json!({ "source": "brep_edge", "edges": [{ "edge": 0, "curve": "line", "budget_mm": 0.01, "budget_basis": "stated_tolerance" }] }));
        let v = view(Some(&table(Some(0.002))), &[a, b], false);
        assert_eq!(v["edges"][0]["budget_basis"], json!("measured_gap"), "{v}");
        assert_eq!(view(None, &[a, b], false), json!({ "source": "mesh", "why": NO_TABLE }));
    }
}
