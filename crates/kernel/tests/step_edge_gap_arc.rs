//! #6594: the measured gap of an arc edge whose vertex stands along the
//! circle. Beside `step_edge_gap.rs`, which holds the same for a line edge.
//! Provenance: our own fixture (`testdata/models/filleted_block.step`).
//!
//! Gate map: covers camcraft_kernel::step_edge_measure and
//! camcraft_kernel::step_edge_gap (the measured gap).

use camcraft_kernel::brep_view::{EdgeKind, edges_of};
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::import_step;
use camcraft_kernel::step_edge_gap::measured_edge_gaps;

/// #6594: the face table starts an arc at the angle of its first vertex. A
/// vertex that stands along the circle, off the end of the edge's own arc,
/// moves the start of the arc that a ride follows.
#[test]
fn a_vertex_along_its_arc_is_part_of_the_measured_gap() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/filleted_block.step");
    let bytes = std::fs::read(path).expect("the block");
    let stop = solidcore::kernel::CancelToken::new();
    let i = import_step(&mut SolidcoreKernel::default(), &bytes, &stop).expect("the block reads");
    let mut r = i.solids[0].record.clone();
    for v in &mut r.vertices {
        v.tolerance = 0.01;
    }
    for e in &mut r.edges {
        e.tolerance = 0.01;
    }
    let before = measured_edge_gaps(&r, &stop);
    let arc = edges_of(&r).into_iter().zip(&before).position(|(k, g)| matches!(k, EdgeKind::Circle { sweep, .. } if sweep < 6.0) && g.is_some_and(|g| g < 1e-3));
    let n = arc.expect("an arc edge with a small gap");
    let EdgeKind::Circle { center, axis, radius, .. } = edges_of(&r)[n] else { panic!("an arc") };
    for end in [0, 1] {
        let v = usize::try_from(r.edges[n].vertices[end]).expect("an index");
        let mut m = r.clone();
        let p = m.vertices[v].point;
        let q = [p[0] - center[0], p[1] - center[1], p[2] - center[2]];
        // 0.003 mm along the circle: the axis is a unit vector across it.
        let along = [axis[1] * q[2] - axis[2] * q[1], axis[2] * q[0] - axis[0] * q[2], axis[0] * q[1] - axis[1] * q[0]];
        for (c, a) in m.vertices[v].point.iter_mut().zip(along) {
            *c += 0.003 * a / radius;
        }
        let gap = measured_edge_gaps(&m, &stop)[n].expect("measured");
        let was = before[n].expect("measured");
        assert!(gap >= 0.002_99 && gap <= was + 0.003_1, "end {end}: {gap} mm, before {was} mm");
    }
}
