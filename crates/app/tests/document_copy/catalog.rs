// Provenance: our own pins of the document copy over CamCraft's example
// catalog and the first-* examples (#7054 S1, plan 1.4 step 1).
use std::path::PathBuf;

use camcraft_app::document_copy::Staged;
use camcraft_app::{project, world};

use super::support::{assert_same_post, copy_of, open, repo};

/// Each `<case>/<case>.camproj` of one catalog family, in name order.
fn family(name: &str) -> Vec<PathBuf> {
    let dir = repo(&format!("examples/catalog/{name}"));
    let mut cases: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter_map(|p| {
            let case = p.file_name()?.to_str()?.to_owned();
            Some(p.join(format!("{case}.camproj")))
        })
        .collect();
    cases.sort();
    assert!(!cases.is_empty(), "catalog family {name} has no case");
    cases
}

/// The first-* example projects.
fn first_examples() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(repo("examples"))
        .expect("examples folder")
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            name.starts_with("first-") && name.ends_with(".camproj")
        })
        .collect();
    out.sort();
    out
}

fn posts_the_same(cases: &[PathBuf]) {
    for path in cases {
        let label = path.file_stem().and_then(|s| s.to_str()).unwrap_or("case").to_owned();
        let live = open(path);
        let copy = copy_of(&live);
        assert_same_post(&label, &live, &copy);
    }
}

mod the_copy_posts_the_catalog_byte_for_byte {
    use super::*;

    #[test]
    fn family_2d() {
        posts_the_same(&family("2d"));
    }
    #[test]
    fn family_3d() {
        posts_the_same(&family("3d"));
    }
    #[test]
    fn family_edm() {
        posts_the_same(&family("edm"));
    }
    #[test]
    fn family_multiaxis() {
        posts_the_same(&family("multiaxis"));
    }
    #[test]
    fn family_probing() {
        posts_the_same(&family("probing"));
    }
    #[test]
    fn family_turning() {
        posts_the_same(&family("turning"));
    }
    #[test]
    fn first_examples_post_the_same() {
        let cases = first_examples();
        assert!(cases.len() >= 4, "the first-* examples: {cases:?}");
        posts_the_same(&cases);
    }
    /// Every family folder has its test above.
    #[test]
    fn each_family_is_pinned() {
        let mut found: Vec<String> = std::fs::read_dir(repo("examples/catalog"))
            .expect("catalog")
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().to_str().map(str::to_owned))
            .collect();
        found.sort();
        assert_eq!(found, ["2d", "3d", "edm", "multiaxis", "probing", "turning"]);
    }
}

/// The copy saves as the document: collect on the copy writes the same
/// text as collect on the live world.
#[test]
fn a_copy_of_a_collected_document_collects_the_same() {
    for path in first_examples().iter().chain(family("2d").iter()) {
        let live = open(path);
        let copy = copy_of(&live);
        let a = project::save_text(&live).expect("save live");
        let b = project::save_text(copy.world()).expect("save copy");
        assert!(a == b, "{}: the copy saves other text", path.display());
    }
}

/// The copy opens without a note: a note is a migration, and a copy is
/// never older than this build.
#[test]
fn a_copy_has_no_load_notes() {
    for path in first_examples() {
        let live = open(&path);
        let file = project::collect(&live);
        let copy = world::new_world();
        let notes = project::apply_noted(&copy, file).expect("the copy opens");
        assert!(notes.is_empty(), "{}: notes {notes:?}", path.display());
        assert!(Staged::of(&live).and_then(Staged::into_world).is_ok(), "{}", path.display());
    }
}
