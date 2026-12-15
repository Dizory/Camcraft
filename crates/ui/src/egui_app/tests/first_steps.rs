//! #7017: the Browser footer and the Properties pane give the same first
//! setup steps, in the same order, from one source list.
//! Gate map: covers ui::egui_app::first_steps, browser_pane (the footer)
//! and op_page::no_operation_page.
//! Provenance: our own tests; no HSMWorks material involved.

use super::pane_fold::harness as blank;
use super::*;
use egui_kittest::kittest::NodeT;

/// The setup words that a guide text names, in the order it names them.
fn names_in(text: &str) -> Vec<&'static str> {
    let low = text.to_lowercase();
    let mut found: Vec<(usize, &'static str)> = Vec::new();
    for (key, name) in [("machine", "Machine"), ("stock", "Stock"), ("origin", "Origin"), ("work zero", "Origin"), ("wcs", "Origin"), ("tool", "Tools")] {
        if let Some(at) = low.find(key) {
            if !found.iter().any(|(_, n)| *n == name) {
                found.push((at, name));
            }
        }
    }
    found.sort();
    found.into_iter().map(|(_, n)| n).collect()
}

#[test]
fn repro_browser_and_properties_name_different_first_steps() {
    let h = blank();
    let browser = h.get_by_label_contains("Setup first").accesskit_node().label().unwrap_or_default();
    let props = h.get_by_label_contains("1. ").accesskit_node().label().unwrap_or_default();
    eprintln!("BROWSER: {browser}\nPROPERTIES: {props}");
    assert_eq!(names_in(&browser), names_in(&props), "both panes name the same steps");
}
