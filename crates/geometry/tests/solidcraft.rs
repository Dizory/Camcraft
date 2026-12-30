//! Solidcraft import is a geometry API, independent of app document wiring.
//! Provenance: our own API contract over the public Solidcraft reader.
//! Gate map (M4.4): covers camcraft_geometry::solidcraft,
//! camcraft_geometry::source_faces.

// #3915: the SolidCraft face names beside the imported facets.
#[path = "solidcraft/source_faces.rs"]
mod source_faces;

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn placed_copies_keep_facet_names_and_share_the_selection_budget() {
    use camcraft_geometry::solidcraft::{Bodies, SolidcraftError};
    let data = include_bytes!("../../../testdata/models/sc_component_linked_twice.sc");
    let catalog = Bodies::read(data).expect("component catalog");
    let pair = catalog.selected(&[1, 0], 1000, 0.005).expect("both instances");
    assert_eq!(pair.len(), 2);
    for (part, x) in pair.iter().zip([60.0, 0.0]) {
        let b = part.mesh.bounds().expect("placed plate");
        for (got, want) in [(b.min.x, x), (b.max.x, x + 40.0), (b.min.y, 0.0),
            (b.max.y, 30.0), (b.min.z, 0.0), (b.max.z, 10.0)] {
            assert!((got - want).abs() < 1e-6, "{b:?}");
        }
        let faces = part.faces.as_ref().expect("face record");
        assert!(faces.tiles(part.mesh.len()));
        assert_eq!(faces.names.len(), 6);
        assert!(faces.names.iter().all(|face| face.name.starts_with("F3:link:")));
    }
    assert_eq!(pair[0].faces, pair[1].faces);
    let total = pair.iter().map(|p| p.mesh.len()).sum::<usize>();
    assert!(matches!(catalog.selected(&[0, 1], total - 1, 0.005), Err(SolidcraftError::TooLarge)));
    assert!(catalog.selected(&[0, 1], total, 0.005).is_ok());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn domain_parser_preserves_the_kernel_refusal_reason() {
    use camcraft_geometry::solidcraft::{parse, SolidcraftError};

    let error = parse(b"not a ZIP container", 1_000, 0.005).expect_err("damaged design must be refused");
    let SolidcraftError::Refused(reason) = error else {
        panic!("damaged design must retain the reader's diagnostic");
    };
    assert!(reason.contains("import_solidcraft") || reason.contains("ZIP") || reason.contains("zip"), "{reason}");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_design_in_inches_lands_at_its_true_size_with_a_note() {
    use camcraft_geometry::solidcraft::parse;

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/design_units_in.sc");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let (mesh, notes, _) = match parse(&bytes, usize::MAX, 0.005) {
        Ok(parsed) => parsed,
        Err(e) => panic!("the inch design is refused: {e}"),
    };
    assert!(notes.iter().any(|n| n.contains("design units 'in'")), "{notes:?}");
    let Some(b) = mesh.bounds() else { panic!("an empty mesh") };
    let near = |got: f64, want: f64| (got - want).abs() < 1e-6;
    assert!(near(b.min.x, 0.0) && near(b.min.y, 0.0) && near(b.min.z, 0.0), "min {:?}", b.min);
    assert!(
        near(b.max.x, 25.4) && near(b.max.y, 50.8) && near(b.max.z, 76.2),
        "max {:?}, want 25.4 x 50.8 x 76.2 mm",
        b.max
    );

    let mm = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.sc");
    let mm_bytes = std::fs::read(&mm).unwrap_or_else(|e| panic!("{}: {e}", mm.display()));
    let (_, mm_notes, _) = match parse(&mm_bytes, usize::MAX, 0.005) {
        Ok(parsed) => parsed,
        Err(e) => panic!("the mm design is refused: {e}"),
    };
    assert!(!mm_notes.iter().any(|n| n.contains("design units")), "{mm_notes:?}");
}
