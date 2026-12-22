//! #8186: the V2 parity table (`docs/design/v2-parity.md`) names each
//! parameter of the kinds that have a V2 planner or an open V2 wiring
//! issue, and has one section for each phase-1 kind. Provenance: our own
//! tests over our own design table.

use std::collections::BTreeSet;

use camcraft_app::operation::{OpParams, OpType, PHASE1_KINDS};

/// The field names of one `OpParams` variant. The pattern has no `..`: a
/// new field of the variant does not compile until its author names it
/// here, and then the test reads the table for it.
macro_rules! fields {
    ($kind:ident { $($f:ident),* $(,)? }) => {{
        #[allow(dead_code)]
        fn named(p: &OpParams) {
            if let OpParams::$kind { $($f: _),* } = p {}
        }
        &[$(stringify!($f)),*][..]
    }};
}

/// The kinds whose table has one row for each field.
fn field_kinds() -> [(OpType, &'static [&'static str]); 3] {
    [
        (
            OpType::Contour,
            fields!(Contour {
                floor_stock,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                side,
                lead,
                tolerance,
                tab_count,
                tab_width,
                tab_height,
                entry,
                helix_radius,
                blend_turns,
                blend_radius,
                links,
                tilt,
                chain_overrides,
                finish,
                finish_feed,
                picks,
            }),
        ),
        (
            OpType::Pocket,
            fields!(Pocket {
                floor_stock,
                stepover,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                strategy,
                entry,
                helix_radius,
                links,
                optimal_load,
                blend_turns,
                blend_radius,
                rest,
                corner_relief,
                tilt,
                pass_start,
                picks,
            }),
        ),
        (
            OpType::Adaptive2D,
            fields!(Adaptive2D {
                stepover,
                stock_to_leave,
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                stepdown,
                feed,
                plunge_feed,
                climb,
                entry,
                helix_radius,
                links,
                optimal_load,
                method,
                troch,
                blend_turns,
                blend_radius,
                rest,
                corner_relief,
                tilt,
                pass_start,
                picks,
            }),
        ),
    ]
}

/// The V2 states that a row can have (#8186 "Wanted").
const STATES: [&str; 4] = ["planned", "partly planned", "refused by name", "not wired"];

fn table() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/v2-parity.md");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The text under the `## <kind>` heading, up to the next `## ` heading.
fn section(doc: &str, kind: OpType) -> Option<String> {
    let head = format!("## {kind}");
    let mut lines = doc.lines().skip_while(|l| l.trim_end() != head);
    lines.next()?;
    Some(lines.take_while(|l| !l.starts_with("## ")).collect::<Vec<_>>().join("\n"))
}

/// The cells of each parameter row: a table line whose first cell is a
/// name in backticks.
fn rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| l.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect())
        .collect()
}

fn has_issue(text: &str) -> bool {
    text.split('#').skip(1).any(|t| t.starts_with(|c: char| c.is_ascii_digit()))
}

#[test]
fn each_field_of_a_parity_kind_has_one_row_and_each_row_a_field() {
    let doc = table();
    for (kind, names) in field_kinds() {
        let text = section(&doc, kind).unwrap_or_else(|| panic!("v2-parity.md has no section `## {kind}`"));
        let named: Vec<String> = rows(&text).iter().map(|r| r[0].trim_matches('`').to_string()).collect();
        let set: BTreeSet<&str> = named.iter().map(String::as_str).collect();
        assert_eq!(set.len(), named.len(), "{kind}: a parameter has two rows");
        let fields: BTreeSet<&str> = names.iter().copied().collect();
        let missing: Vec<_> = fields.difference(&set).collect();
        let stale: Vec<_> = set.difference(&fields).collect();
        assert!(missing.is_empty(), "{kind}: the parity table names no row for {missing:?}");
        assert!(stale.is_empty(), "{kind}: the parity table has rows for no field: {stale:?}");
    }
}

#[test]
fn each_row_has_a_state_and_a_record() {
    let doc = table();
    for (kind, _) in field_kinds() {
        let text = section(&doc, kind).unwrap_or_default();
        for row in rows(&text) {
            assert_eq!(row.len(), 6, "{kind}: row {row:?} needs the six columns of the table");
            assert!(row[1] == "yes" || row[1] == "no", "{kind}: {}: the old planner column is yes or no", row[0]);
            assert!(STATES.contains(&row[2].as_str()), "{kind}: {}: V2 state {:?} is not one of {STATES:?}", row[0], row[2]);
            let record = !row[4].is_empty() && row[4] != "-";
            assert!(record || has_issue(&row[5]), "{kind}: {}: no file and line, test or issue", row[0]);
            if row[2] != "planned" {
                assert!(has_issue(&row[5]), "{kind}: {}: a row that V2 does not plan names its issue", row[0]);
            }
        }
    }
}

#[test]
fn each_phase1_kind_has_a_section_and_its_issue() {
    let doc = table();
    let with_fields: Vec<OpType> = field_kinds().iter().map(|(k, _)| *k).collect();
    for kind in PHASE1_KINDS {
        let text = section(&doc, kind).unwrap_or_else(|| panic!("v2-parity.md has no section `## {kind}`"));
        assert!(has_issue(&text), "{kind}: the section names no issue");
        if !with_fields.contains(&kind) {
            assert!(text.contains("not wired"), "{kind}: a kind with no V2 planner reads \"not wired\"");
        }
    }
}
