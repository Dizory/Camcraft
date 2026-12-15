//! #7046: a catalog case posts its committed program also when it is
//! opened and posted as saved (`camcraft-cli process`: the operations
//! whose stamp is current keep their saved cache), not only when every
//! operation is regenerated. A cache that an earlier writer snapped to
//! the 1 nm lattice (before #5790) can sit on a 0.0005 mm posting tie
//! that the generated value is just under, and one job then posts two
//! programs. Provenance: clean-room test over CamCraft's own project file,
//! CLI and post.

use std::fs;
use std::process::Command;

use camcraft_app::{model, project, setup, world};

use super::support::{discover_cases, repo, CatalogCase};

/// Every coordinate of a saved cache sits on the 1 nm lattice while many
/// sit off the 1 um lattice: the cache was written by the snapping writer
/// of before #5790. An exact cache has values off the 1 nm lattice.
fn snapped(values: &[f64]) -> bool {
    let off = |v: f64, scale: f64| ((v * scale).round() - v * scale).abs() > 1e-6;
    let off_um = values.iter().filter(|v| off(**v, 1e3)).count();
    off_um >= 20 && !values.iter().any(|v| off(*v, 1e6))
}

fn snapped_ops(case: &CatalogCase) -> Vec<String> {
    let w = world::new_world();
    let proj = case.dir.join(format!("{}.camproj", case.name));
    if let Err(e) = project::load_noted(&w, &proj) {
        return vec![format!("load {}: {e}", proj.display())];
    }
    let mut out = Vec::new();
    for (name, entity) in setup::operation_order(&w) {
        let Some(tp) = model::toolpath_of(&w, &entity) else { continue };
        let values: Vec<f64> = tp
            .path
            .moves
            .iter()
            .flat_map(|m| [m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z])
            .collect();
        if snapped(&values) {
            out.push(name);
        }
    }
    out
}

#[test]
fn snapped_lattice_reads_only_a_snapped_cache() {
    let snapped_cache: Vec<f64> = (0..40).map(|k| 1.0 + f64::from(k) * 0.000_137).collect();
    assert!(snapped(&snapped_cache));
    let exact_cache: Vec<f64> = snapped_cache.iter().map(|v| v + 1e-9 / 3.0).collect();
    assert!(!snapped(&exact_cache), "a value off the 1 nm lattice is exact");
    let whole_mm: Vec<f64> = (0..40).map(f64::from).collect();
    assert!(!snapped(&whole_mm), "a path on the 1 um lattice proves nothing");
}

/// #7046: no committed catalog case carries a cache from the snapping
/// writer; `cargo xtask catalog --case <family/case>` writes it exact.
#[test]
fn no_catalog_case_carries_a_snapped_cache() {
    let mut bad = Vec::new();
    for case in discover_cases(&repo("examples/catalog")) {
        if super::refusal::expects_refusal(&case.dir) {
            continue;
        }
        for op in snapped_ops(&case) {
            bad.push(format!("{}/{}: {op}", case.family, case.name));
        }
    }
    assert!(bad.is_empty(), "snapped caches (rebuild with cargo xtask catalog): {bad:?}");
}

/// The CLI's `process` posts the case as opened; that program must be
/// the committed one (the regenerated program of `regenerates`).
fn posts_as_opened(case: &CatalogCase) -> Result<(), String> {
    let label = format!("{}/{}", case.family, case.name);
    let work = std::env::temp_dir()
        .join(format!("camcraft-catalog-opened-{}", std::process::id()))
        .join(&case.family)
        .join(&case.name);
    let _ = fs::remove_dir_all(&work);
    super::support::copy_dir_all(&case.dir, &work);
    let out = work.join("opened.nc");
    let run = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
        .arg("process")
        .arg(work.join(format!("{}.camproj", case.name)))
        .arg("-o")
        .arg(&out)
        .output()
        .map_err(|e| format!("{label}: run camcraft-cli: {e}"))?;
    let got = fs::read(&out).map_err(|e| {
        format!("{label}: no program ({e}); stderr: {}", String::from_utf8_lossy(&run.stderr))
    })?;
    let want = fs::read(case.dir.join(format!("{}.nc", case.name)))
        .map_err(|e| format!("{label}: read committed .nc: {e}"))?;
    let _ = fs::remove_dir_all(&work);
    if got == want {
        return Ok(());
    }
    let (g, w) = (String::from_utf8_lossy(&got), String::from_utf8_lossy(&want));
    let first = g.lines().zip(w.lines()).enumerate().find(|(_, (a, b))| a != b);
    Err(match first {
        Some((i, (a, b))) => format!("{label}: line {} posts `{a}` as opened, committed `{b}`", i + 1),
        None => format!("{label}: programs differ in length"),
    })
}

/// #7046: the 2D Adaptive case that posted eight coordinates 1 um off
/// through `camcraft-cli process` while its regenerated program matched.
#[test]
fn adaptive_pocket_posts_its_program_as_opened() {
    let case = discover_cases(&repo("examples/catalog"))
        .into_iter()
        .find(|c| c.family == "2d" && c.name == "adaptive-pocket")
        .expect("catalog case 2d/adaptive-pocket");
    if let Err(e) = posts_as_opened(&case) {
        panic!("{e}");
    }
}
