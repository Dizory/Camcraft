//! #6707: SolidCraft keeps the body of a component (a linked design, a
//! placed copy, a moved component) once, in the component's own frame, and
//! its placements in `document.json` `occurrences`. The single-body reader does not
//! apply them, so it refuses such a body by name. It never imports the body
//! at another place. A body of the design's root (component 0) imports as
//! before. SolidCraft places the box two times (at x 0 and x 60) in
//! `sc_component_linked_twice.sc`, and 20 mm up in the two
//! `sc_component_moved` designs. In each one the cached body is the box at
//! the origin.
//! Provenance: our own designs, made for this test with solidcraft-cli
//! command scripts. The box "Plate" is `solid.box` 40 x 30 x 10 mm at the
//! origin. `sc_root_box_0_62.sc` is that box (0.62.0).
//! `sc_component_linked_twice.sc` links it two times with
//! `component.insert_design`, at x 0 and (`reuse`) at x 60 (0.62.0).
//! `sc_component_moved.sc` (0.62.0) and `sc_component_moved_0_50.sc`
//! (0.50.0) move it into a new component with `component.create` and
//! `component.move_bodies`, then `occurrence.move` it by z 20.

use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcraft::Catalog;
use serde_json::{Value, json};
use solidcore::kernel::CancelToken;

use super::names::FINAL;
use super::{import, refused};
use crate::sc_util::Parts;

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/models")
        .join(name);
    match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => panic!("{}: {e}", path.display()),
    }
}

#[test]
fn a_body_in_a_component_is_refused_by_name() {
    for name in [
        "sc_component_linked_twice.sc",
        "sc_component_moved.sc",
        "sc_component_moved_0_50.sc",
    ] {
        refused(
            name,
            &fixture(name),
            "the final body 'Plate' is in a component (an assembly, a linked design or a placed \
             copy): its placement is not imported yet",
        );
    }
}

#[test]
fn a_root_body_of_the_same_release_imports_where_the_design_has_it() {
    let i = match import(&fixture("sc_root_box_0_62.sc")) {
        Ok(i) => i,
        Err(e) => panic!("sc_root_box_0_62.sc: {e}"),
    };
    assert_eq!(i.solid.name, "Plate");
    let (lo, hi) = (i.solid.measure.min, i.solid.measure.max);
    let want = [40.0, 30.0, 10.0];
    for a in 0..3 {
        assert!(lo[a].abs() < 1e-6, "min {lo:?}, want the origin");
        assert!(
            (hi[a] - want[a]).abs() < 1e-6,
            "max {hi:?}, want {want:?} mm"
        );
    }
}

#[test]
fn a_model_body_with_another_component_or_no_count_is_refused() {
    let p = Parts::sample();
    for (case, value, want) in [
        (
            "component 1",
            Some(json!(1)),
            "the final body 'Body1' is in a component",
        ),
        (
            "component 7",
            Some(json!(7)),
            "the final body 'Body1' is in a component",
        ),
        (
            "text",
            Some(json!("0")),
            "the final body names no component",
        ),
        (
            "negative",
            Some(json!(-1)),
            "the final body names no component",
        ),
        ("missing", None, "the final body names no component"),
    ] {
        let mut c = p.clone();
        c.manifest(|m| match &value {
            Some(v) => m["model"]["model_bodies"][FINAL]["component"] = v.clone(),
            None => {
                if let Some(o) = m["model"]["model_bodies"][FINAL].as_object_mut() {
                    o.remove("component");
                }
            }
        });
        refused(case, &c.build(), want);
    }
}

#[test]
fn catalog_lists_the_physical_placements_from_saved_designs() {
    let stop = CancelToken::new();
    for (file, wanted) in [
        ("sc_root_box_0_62.sc", vec![(None, 0, "", [0.0, 0.0, 0.0])]),
        (
            "sc_component_moved.sc",
            vec![(Some(3), 2, "Comp:1", [0.0, 0.0, 20.0])],
        ),
        (
            "sc_component_moved_0_50.sc",
            vec![(Some(3), 2, "Comp:1", [0.0, 0.0, 20.0])],
        ),
        (
            "sc_component_linked_twice.sc",
            vec![
                (Some(2), 1, "part:1", [0.0, 0.0, 0.0]),
                (Some(4), 1, "part:2", [60.0, 0.0, 0.0]),
            ],
        ),
    ] {
        let catalog =
            Catalog::read(&fixture(file), &stop).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(catalog.items().len(), wanted.len(), "{file}");
        for (i, (item, (occurrence, component, label, translation))) in
            catalog.items().iter().zip(wanted).enumerate()
        {
            assert_eq!(item.id, i);
            assert_eq!(item.body, "Plate");
            assert_eq!(item.occurrence, occurrence);
            assert_eq!(item.component, component);
            assert_eq!(item.label, label);
            assert!(!item.hidden);
            assert_eq!(&item.transform[3][..3], &translation);
            assert_eq!(item.definition, catalog.items()[0].definition);
            let decoded = catalog
                .decode(&mut SolidcoreKernel::default(), i, &stop)
                .expect("local body");
            for (axis, extent) in [40.0, 30.0, 10.0].into_iter().enumerate() {
                assert!(decoded.solid.measure.min[axis].abs() < 1e-6);
                assert!((decoded.solid.measure.max[axis] - extent).abs() < 1e-6);
            }
            assert_eq!(decoded.names.expect("format-10 face names").len(), 6);
        }
        let err = catalog
            .decode(&mut SolidcoreKernel::default(), usize::MAX, &stop)
            .expect_err("invalid row");
        assert!(err.to_string().contains("out of range"));
    }
}

fn linked_parts() -> Parts {
    Parts {
        entries: crate::sc_util::entries(&fixture("sc_component_linked_twice.sc")),
    }
}

fn document(p: &mut Parts, mutate: impl FnOnce(&mut Value)) {
    let mut doc = p.json("document.json");
    mutate(&mut doc);
    p.set_json("document.json", &doc);
    p.rekey();
}

#[test]
fn catalog_marks_hidden_occurrences_without_omitting_any_bodies() {
    let stop = CancelToken::new();
    for (visibility, hidden) in [
        (json!({"hidden_bodies": ["Plate"]}), [true, false]),
        (json!({"hidden_bodies": ["Plate (part:2)"]}), [false, true]),
        (json!({"hidden_occurrences": [[4]]}), [false, true]),
        (json!({"hidden_folders": ["o:2/bodies"]}), [true, false]),
        (json!({"hidden_occurrences": [[4, 99]]}), [false, false]),
        (json!({"hidden_folders": ["c0/bodies"]}), [false, false]),
        (json!({"hidden_folders": ["o:4/g10"]}), [false, true]),
    ] {
        let mut p = linked_parts();
        document(&mut p, |doc| {
            doc["visibility"] = visibility;
            doc["browser_groups"] = json!([
                {"id": 10, "name": "Fixtures", "component": 1, "folder": "bodies", "items": [11]},
                {"id": 11, "name": "Plates", "component": 1, "folder": "bodies", "parent": 10, "items": ["Plate"]}
            ]);
        });
        let catalog = Catalog::read(&p.build(), &stop).expect("catalog with saved visibility");
        assert_eq!(
            catalog
                .items()
                .iter()
                .map(|item| item.hidden)
                .collect::<Vec<_>>(),
            hidden
        );
        for item in catalog.items() {
            assert!(
                catalog
                    .decode(&mut SolidcoreKernel::default(), item.id, &stop)
                    .is_ok()
            );
        }
    }

    let mut p = Parts {
        entries: crate::sc_util::entries(&fixture("sc_root_box_0_62.sc")),
    };
    document(&mut p, |doc| {
        doc["visibility"] = json!({"hidden_folders": ["c0/bodies"]})
    });
    let catalog = Catalog::read(&p.build(), &stop).expect("hidden root catalog");
    assert_eq!(catalog.items().len(), 1);
    assert!(catalog.items()[0].hidden);
}

#[test]
fn catalog_disambiguates_hidden_bodies_with_duplicate_placement_labels() {
    let mut p = linked_parts();
    document(&mut p, |doc| {
        doc["occurrences"][1]["name"] = doc["occurrences"][0]["name"].clone();
        doc["visibility"] = json!({"hidden_bodies": ["\"Plate\"@occ[4]"]});
    });
    let catalog =
        Catalog::read(&p.build(), &CancelToken::new()).expect("duplicate occurrence labels");
    let items = catalog.items();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].label, items[1].label);
    assert!(!items[0].hidden);
    assert!(items[1].hidden);
}

const ROTATED: [[f64; 4]; 4] = [
    [0.0, 1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [60.0, 0.0, 0.0, 1.0],
];

#[test]
fn catalog_keeps_column_major_rotation_and_separate_final_definitions() {
    let mut p = linked_parts();
    document(&mut p, |doc| {
        doc["occurrences"][1]["transform"] = json!(ROTATED);
        doc["features"]
            .as_array_mut()
            .expect("features")
            .push(json!({
                "id": 5, "type": "box", "component": 0
            }));
    });
    p.manifest(|m| {
        let mut root = m["model"]["model_bodies"][0].clone();
        root["component"] = json!(0);
        root["feature"] = json!(5);
        root["name"] = json!("Root plate");
        m["model"]["model_bodies"]
            .as_array_mut()
            .expect("model bodies")
            .push(root);
        m["model"]["states"][0]["bodies"] = json!([[0, 2]]);
    });
    let catalog = Catalog::read(&p.build(), &CancelToken::new()).expect("three placed rows");
    let rows = catalog.items();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1].transform, ROTATED);
    assert_eq!(rows[0].definition, rows[1].definition);
    assert_ne!(rows[1].definition, rows[2].definition);
    assert_eq!(rows[2].occurrence, None);
    assert_eq!(rows[2].body, "Root plate");
}

#[test]
fn catalog_refuses_unsupported_or_malformed_placements() {
    for (field, invalid, want) in [
        ("parent", json!(1), "nested"),
        ("component", json!(999), "invalid component"),
        ("id", json!(2), "duplicate"),
        ("transform", json!([1.0, 2.0]), "non-rigid"),
        (
            "transform",
            json!([
                [2.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ]),
            "non-rigid",
        ),
        (
            "transform",
            json!([
                [-1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ]),
            "non-rigid",
        ),
    ] {
        let mut p = linked_parts();
        document(&mut p, |doc| doc["occurrences"][1][field] = invalid);
        catalog_refused(&p, want);
    }

    let mut p = linked_parts();
    document(&mut p, |doc| doc["occurrences"] = json!([]));
    catalog_refused(&p, "no occurrence");
    let mut p = linked_parts();
    document(&mut p, |doc| {
        doc["body_offsets"] = json!({"Plate": ROTATED})
    });
    catalog_refused(&p, "legacy");
    let mut p = linked_parts();
    document(&mut p, |doc| {
        doc["features"]
            .as_array_mut()
            .expect("features")
            .push(json!({
                "id": 5, "type": "pattern", "suppressed": true, "occurrences": [4]
            }));
    });
    catalog_refused(&p, "patterned");
    let mut p = linked_parts();
    p.manifest(|m| m["model"]["model_bodies"][0]["feature"] = json!(999));
    catalog_refused(&p, "missing feature");
    let mut p = linked_parts();
    document(&mut p, |doc| doc["name"] = json!("x".repeat(1025)));
    catalog_refused(&p, "oversized SolidCraft design name");
    let mut p = linked_parts();
    let mut payload = p.get("cache/bodies.bin");
    payload[..8].copy_from_slice(b"SCMESH01");
    p.set("cache/bodies.bin", payload);
    p.rekey();
    catalog_refused(&p, "mesh body");
}

#[test]
fn catalog_bounds_placement_expansion_and_checks_all_final_runs() {
    let mut p = linked_parts();
    document(&mut p, |doc| {
        let template = doc["occurrences"][0].clone();
        doc["occurrences"] = Value::Array(
            (10..5011)
                .map(|id| {
                    let mut occurrence = template.clone();
                    occurrence["id"] = json!(id);
                    occurrence
                })
                .collect(),
        );
    });
    p.manifest(|m| {
        let mut second = m["model"]["model_bodies"][0].clone();
        second["name"] = json!("Another plate");
        m["model"]["model_bodies"]
            .as_array_mut()
            .expect("model bodies")
            .push(second);
        m["model"]["states"][0]["bodies"] = json!([[0, 2]]);
    });
    catalog_refused(&p, "exceeds");

    let mut p = linked_parts();
    p.manifest(|m| m["model"]["states"][0]["bodies"] = json!([[0, 1], [1, 1]]));
    catalog_refused(&p, "body run out of range");
    let mut p = linked_parts();
    p.manifest(|m| m["model"]["states"][0]["bodies"] = json!([[0, 1], [0, 1]]));
    catalog_refused(&p, "listed twice");
}

#[track_caller]
fn catalog_refused(parts: &Parts, want: &str) {
    let error = Catalog::read(&parts.build(), &CancelToken::new()).expect_err("invalid catalog");
    assert!(
        error.to_string().contains(want),
        "'{error}' does not say '{want}'"
    );
}
