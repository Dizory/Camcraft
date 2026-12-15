//! #3596: an operation on an EXAMPLE condition row posts, and the post
//! result carries a notice for it that the app shows; a real row gets
//! none. Provenance: our own tests over our own synthetic fixture.

use super::*;

const NOTICE: &str = "uses EXAMPLE condition";

/// The fixture with the notes of the rows `ids` replaced by `notes`.
fn with_notes(ids: &[&str], notes: &str) -> String {
    let mut m: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    for row in m["edm"]["conditions"].as_array_mut().expect("conditions") {
        if ids.contains(&row["id"].as_str().unwrap_or_default()) {
            row["notes"] = serde_json::json!(notes);
        }
    }
    m.to_string()
}

fn posted(world: &World) -> posting::Posted {
    let dir = tempfile::tempdir().expect("a temp folder");
    posting::post_script(world, &dir.path().join("example-row.nc"), cps(WIRE)).expect("the post is not blocked")
}

fn notices(p: &posting::Posted) -> Vec<&String> {
    p.warnings.iter().filter(|w| w.contains(NOTICE)).collect()
}

/// #3596 Done means: the post with an EXAMPLE row gives the program, and
/// the post result names the operation and the row. The program is the
/// same program a real row posts: the notice writes nothing into it.
#[test]
fn an_example_row_posts_and_the_result_carries_its_notice() {
    let example = posted(&punch_doc(&with_notes(&["C110"], "EXAMPLE - invented, replace it")));
    assert_eq!(
        notices(&example),
        [&"operation Punch1: uses EXAMPLE condition C110 of the machine file - its values are not your control's; replace the row with your control's condition before you cut".to_owned()],
        "{:?}",
        example.warnings
    );
    let real = posted(&punch_doc(FIXTURE));
    assert!(notices(&real).is_empty(), "a real row: {:?}", real.warnings);
    assert_eq!(example.program, real.program, "the notice is not in the program");
}

/// The rule of the Sodick posts: notes that start with EXAMPLE, in any
/// case and after blanks. A row that only mentions an example is real.
#[test]
fn only_notes_that_start_with_example_give_the_notice() {
    let lower = posted(&punch_doc(&with_notes(&["C110"], "  example row")));
    assert_eq!(notices(&lower).len(), 1, "{:?}", lower.warnings);
    let mention = posted(&punch_doc(&with_notes(&["C110"], "own row, not an EXAMPLE")));
    assert!(notices(&mention).is_empty(), "{:?}", mention.warnings);
}

/// A skim's condition is selected inside the section: an EXAMPLE skim row
/// gives its own notice, and the real rough row gives none.
#[test]
fn an_example_skim_row_gives_its_own_notice() {
    let world = punch_doc_with(&with_notes(&["S31"], "EXAMPLE"), vec![skim("S21", false), skim("S31", true)], 0.0, AfterOperation::None);
    let p = posted(&world);
    let n = notices(&p);
    assert_eq!(n.len(), 1, "{n:?}");
    assert!(n[0].starts_with("operation Punch1: uses EXAMPLE condition S31 "), "{n:?}");
}
