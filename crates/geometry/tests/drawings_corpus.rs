//! #5149: Real-world DXF and SVG corpus + deterministic mutation tests.

use std::path::PathBuf;

use camcraft_geometry::dxf::{self, Limits};
use camcraft_geometry::sketch_chains::{self, ChainOptions};
use camcraft_geometry::svg;

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("testdata/drawings")
}

#[test]
fn dxf_and_svg_corpus_parse_resolve_units_and_chain_without_panic() {
    let dir = corpus_dir();
    let dxf_files = [
        "acad_r12.dxf",
        "acad_r2000.dxf",
        "acad_r2013.dxf",
        "inventor_blocks.dxf",
        "librecad_plate.dxf",
    ];
    for name in dxf_files {
        let bytes = std::fs::read(dir.join(name)).expect(name);
        let doc = dxf::parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let _chains = sketch_chains::chain(&doc.primitives, ChainOptions { join_tolerance: 0.01 });
    }

    let svg_bytes = std::fs::read(dir.join("inkscape_plate.svg")).expect("inkscape_plate.svg");
    let doc = svg::parse(&svg_bytes, None).expect("inkscape_plate.svg");
    let _chains = sketch_chains::chain(&doc.primitives, ChainOptions { join_tolerance: 0.01 });
}

#[test]
fn deterministic_mutations_never_panic_under_tight_limits() {
    let dir = corpus_dir();
    let tight = Limits {
        max_bytes: 64 * 1024,
        max_entities: 256,
        ..Limits::default()
    };

    for (file, is_svg) in [("librecad_plate.dxf", false), ("inkscape_plate.svg", true)] {
        let base = std::fs::read(dir.join(file)).expect(file);
        let mut seed: u64 = 0x5149_5eed;
        for step in 0..32 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let cut = (seed as usize) % base.len().max(1);
            let mut mutated = base[..cut].to_vec();
            if step % 2 == 0 {
                mutated.extend_from_slice(&base[cut..]);
            }
            if is_svg {
                if let Ok(doc) = svg::parse_with_limits(&mutated, None, tight) {
                    let _ = sketch_chains::chain(&doc.primitives, ChainOptions { join_tolerance: 0.01 });
                }
            } else if let Ok(doc) = dxf::parse_with_limits(&mutated, tight) {
                let _ = sketch_chains::chain(&doc.primitives, ChainOptions { join_tolerance: 0.01 });
            }
        }
    }
}
