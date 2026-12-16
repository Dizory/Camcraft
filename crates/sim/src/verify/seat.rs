//! The part's undersides and the floor a mark must leave on them
//! (#1595, review of PR #1615): an Engrave or a Trace may lower the
//! part's surface under its cutter, but never to within [`MARK_FLOOR`]
//! of the surface the material there rests on - the part's underside,
//! or the roof of a void inside it. Past that the cut is a
//! breakthrough, whatever depth the operation states.
//!
//! Provenance: our own law (`docs/decisions/1595-engrave-mark-law.md`)
//! over this module's closed-shell reading - a facet is an underside
//! when the solid stands just above it and air just below, by the same
//! vertical-ray parity the solid law uses ([`super::solid_index`]). The
//! winding is never trusted. No vendor material consulted.

use super::solid_index::SolidIndex;
use crate::geometry::{Point3, Triangle};

/// The least thickness of the part a mark leaves standing on its
/// underside, mm: under it the cutter has broken through in every way
/// that matters on a machine (a web the tool's runout and the sheet's
/// flatness tear open). One number for the operation's law and the
/// program sim's credit alike.
pub const MARK_FLOOR: f64 = 0.2;

/// How far off a facet the solid is asked "material or air?", mm.
const PROBE: f64 = 1e-6;

/// A tessellated vertical curved-wall chord sliver (e.g., staggered rings
/// on a vertical cylinder, cove, or extruded curved font wall): nearly
/// vertical (`|nz| / |n| < 0.15`, steeper than ~81.4 deg) with a horizontal
/// projection altitude under 0.02 mm. Physically a vertical wall chord, not
/// an underside or ceiling.
#[must_use]
pub(crate) fn is_vertical_wall_sliver(t: &Triangle) -> bool {
    let (ux, uy, uz) = (t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z);
    let (vx, vy, vz) = (t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z);
    let (nx, ny, nz) = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx);
    let n_len = (nx * nx + ny * ny + nz * nz).sqrt();
    if !n_len.is_finite() || n_len == 0.0 {
        return true;
    }
    let cos_z = nz.abs() / n_len;
    if cos_z <= 1e-6 {
        return true;
    }
    if cos_z < 0.15 {
        let e1 = (t.b.x - t.a.x).hypot(t.b.y - t.a.y);
        let e2 = (t.c.x - t.b.x).hypot(t.c.y - t.b.y);
        let e3 = (t.a.x - t.c.x).hypot(t.a.y - t.c.y);
        let max_xy = e1.max(e2).max(e3);
        if max_xy > 0.0 && (nz.abs() / max_xy) < 0.02 {
            return true;
        }
    }
    false
}

/// The facets of `facets` that are undersides: the solid stands just
/// above the facet and air just below it. A facet between two bodies of
/// one part (material on both sides) is not one, and neither is a
/// vertical wall (including curved-wall tessellation chord slivers). `None`
/// when the mesh cannot be read (a non-finite vertex): the caller fails
/// closed. A facet whose column cannot be read is kept as an underside - a
/// floor too many, never one too few.
#[must_use]
pub fn undersides(facets: &[Triangle]) -> Option<Vec<Triangle>> {
    let mut index = SolidIndex::build(facets)?;
    let mut out = Vec::new();
    for t in facets {
        let det = (t.b.x - t.a.x) * (t.c.y - t.a.y) - (t.b.y - t.a.y) * (t.c.x - t.a.x);
        if det == 0.0 || !det.is_finite() || is_vertical_wall_sliver(t) {
            continue; // a vertical wall has no floor to leave
        }
        let bary = |w0: f64, w1: f64, w2: f64| {
            Point3::new(
                w0 * t.a.x + w1 * t.b.x + w2 * t.c.x,
                w0 * t.a.y + w1 * t.b.y + w2 * t.c.y,
                w0 * t.a.z + w1 * t.b.z + w2 * t.c.z,
            )
        };
        // Read at the centre and half way to each corner, retrying at nearby
        // strictly interior barycentric points so thin triangles never step
        // outside their own boundary or divide by a small determinant.
        let mut under_at = |w: [f64; 3]| {
            [
                w,
                [w[0] * 0.999 + 0.0007, w[1] * 0.999 + 0.0002, w[2] * 0.999 + 0.0001],
                [w[0] * 0.999 + 0.0002, w[1] * 0.999 + 0.0007, w[2] * 0.999 + 0.0001],
            ]
            .into_iter()
            .find_map(|[w0, w1, w2]| {
                let s = bary(w0, w1, w2);
                let col = index.column(s.x, s.y)?;
                // Parity of the crossings above a height: odd is inside.
                let inside = |h: f64| col.iter().filter(|(cz, _)| *cz > h).count() % 2 == 1;
                s.z.is_finite().then(|| inside(s.z + PROBE) && !inside(s.z - PROBE))
            })
            .unwrap_or(true)
        };
        if [
            [1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0],
            [2.0 / 3.0, 1.0 / 6.0, 1.0 / 6.0],
            [1.0 / 6.0, 2.0 / 3.0, 1.0 / 6.0],
            [1.0 / 6.0, 1.0 / 6.0, 2.0 / 3.0],
        ]
        .into_iter()
        .any(&mut under_at)
        {
            out.push(*t);
        }
    }
    Some(out)
}

/// The floor a mark must leave, as a solid the cutter may not enter:
/// every underside of `facets` raised into a closed prism `floor` high.
/// Read with the solid law, a cutting edge that enters it stands less
/// than `floor` above the part's underside (or a void's roof) - through
/// the part, or all but. Empty for a `floor` that is not positive and
/// finite; `None` when the mesh cannot be read.
#[must_use]
pub fn seat_skin(facets: &[Triangle], floor: f64) -> Option<Vec<Triangle>> {
    if !(floor.is_finite() && floor > 0.0) {
        return Some(Vec::new());
    }
    let under = undersides(facets)?;
    let up = |p: Point3| Point3::new(p.x, p.y, p.z + floor);
    let mut out = Vec::with_capacity(under.len() * 8);
    for t in &under {
        let (a, b, c) = (t.a, t.b, t.c);
        let (a1, b1, c1) = (up(a), up(b), up(c));
        out.push(Triangle::new(a, b, c));
        out.push(Triangle::new(a1, b1, c1));
        for (p, q, p1, q1) in [(a, b, a1, b1), (b, c, b1, c1), (c, a, c1, a1)] {
            out.push(Triangle::new(p, q, q1));
            out.push(Triangle::new(p, q1, p1));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::cube;

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    fn zs(f: &[Triangle]) -> Vec<f64> {
        let mut z: Vec<f64> = f.iter().map(|t| (t.a.z + t.b.z + t.c.z) / 3.0).collect();
        z.sort_by(f64::total_cmp);
        z
    }

    #[test]
    fn a_blocks_only_underside_is_its_bottom_face_whatever_the_winding() {
        let block = cube(p(0.0, 0.0, 0.0), p(20.0, 20.0, 10.0)).facets.to_vec();
        assert_eq!(zs(&undersides(&block).expect("read")), vec![0.0, 0.0]);
        // Every facet wound the other way: the same two facets.
        let flipped: Vec<Triangle> = block.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
        assert_eq!(zs(&undersides(&flipped).expect("read")), vec![0.0, 0.0]);
    }

    #[test]
    fn a_face_between_two_bodies_of_the_part_is_not_an_underside() {
        // A boss standing on a block: its bottom face lies on the
        // block's top, material on both sides.
        let mut part = cube(p(0.0, 0.0, 0.0), p(40.0, 40.0, 10.0)).facets.to_vec();
        part.extend(cube(p(30.0, 0.0, 10.0), p(40.0, 40.0, 15.0)).facets.iter().copied());
        assert_eq!(zs(&undersides(&part).expect("read")), vec![0.0, 0.0]);
    }

    #[test]
    fn the_roof_of_a_void_is_an_underside() {
        // A bridge: two feet and a deck over a tunnel along Y.
        let mut part = cube(p(0.0, 0.0, 0.0), p(10.0, 20.0, 6.0)).facets.to_vec();
        part.extend(cube(p(30.0, 0.0, 0.0), p(40.0, 20.0, 6.0)).facets.iter().copied());
        part.extend(cube(p(0.0, 0.0, 6.0), p(40.0, 20.0, 8.0)).facets.iter().copied());
        let u = undersides(&part).expect("read");
        assert!(u.iter().any(|t| t.a.z == 6.0 && t.b.z == 6.0 && t.c.z == 6.0), "the deck's underside over the tunnel: {:?}", zs(&u));
        assert!(u.iter().all(|t| t.a.z <= 6.0), "no top face: {:?}", zs(&u));
    }

    #[test]
    fn the_skin_is_a_closed_prism_per_underside_and_nothing_for_no_floor() {
        let block = cube(p(0.0, 0.0, 0.0), p(20.0, 20.0, 10.0)).facets.to_vec();
        let skin = seat_skin(&block, 0.2).expect("read");
        assert_eq!(skin.len(), 16);
        let top = skin.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max);
        assert_eq!(top, 0.2);
        for none in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(seat_skin(&block, none).expect("read").is_empty(), "{none}");
        }
    }

    #[test]
    fn a_mesh_that_cannot_be_read_is_refused() {
        let mut block = cube(p(0.0, 0.0, 0.0), p(20.0, 20.0, 10.0)).facets.to_vec();
        block[0] = Triangle::new(p(f64::NAN, 0.0, 0.0), block[0].b, block[0].c);
        assert!(undersides(&block).is_none() && seat_skin(&block, 0.2).is_none());
    }

    #[test]
    fn vertical_curved_wall_chord_sliver_is_not_classified_as_underside() {
        // A vertical curved-wall tessellation chord leaning outward by 0.004 mm
        // over 0.15 mm vertically (|nz|/|n| ~ 0.026, h_xy ~ 0.004 mm) must be
        // treated as a vertical wall, not an underside at Z = 18.5.
        let sliver = Triangle::new(
            p(17.9673527, -10.6607523, 18.5),
            p(18.5720369, -10.6352023, 18.5),
            p(18.2122072, -10.6543648, 18.35),
        );
        assert!(is_vertical_wall_sliver(&sliver));
        // A real horizontal bottom facet (even a narrow sliver triangle) is not a vertical wall.
        let flat_sliver = Triangle::new(p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(0.5, 0.003, 0.0));
        assert!(!is_vertical_wall_sliver(&flat_sliver));
        // A genuine sloped underside (45 deg overhang) is not a vertical wall.
        let overhang = Triangle::new(p(0.0, 0.0, 5.0), p(5.0, 0.0, 5.0), p(0.0, 1.0, 6.0));
        assert!(!is_vertical_wall_sliver(&overhang));

        // End-to-end pin through undersides(): a vertical chord sliver sitting on a
        // solid block's wall (with solid above its midpoint and air below) is skipped,
        // while the real bottom face at Z = 0 stays classified as an underside.
        let mut part = cube(p(0.0, 0.0, 0.0), p(20.0, 20.0, 10.0)).facets.to_vec();
        // Place a tiny overhanging vertical-wall chord sliver jutting out 0.004 mm at Z = 9.5..9.35.
        part.push(Triangle::new(p(10.0, 19.996, 9.5), p(10.6, 19.996, 9.5), p(10.3, 20.0, 9.35)));
        let u = undersides(&part).expect("read");
        assert_eq!(zs(&u), vec![0.0, 0.0], "only the real bottom face is an underside: {:?}", zs(&u));

        // Counter-test through undersides(): a real steep overhang (~85 deg, cos_z < 0.15
        // but 0.5 mm horizontal run >= 0.02 mm) stays classified as an underside.
        let mut with_real_overhang = cube(p(0.0, 0.0, 0.0), p(20.0, 20.0, 10.0)).facets.to_vec();
        let steep_real = Triangle::new(p(5.0, 19.5, 9.0), p(15.0, 19.5, 9.0), p(10.0, 20.0, 3.0));
        assert!(!is_vertical_wall_sliver(&steep_real));
        with_real_overhang.push(steep_real);
        let u2 = undersides(&with_real_overhang).expect("read");
        assert!(
            u2.iter().any(|t| ((t.a.z + t.b.z + t.c.z) / 3.0 - 7.0).abs() < 1e-6),
            "0.5 mm-run steep overhang must stay reported as an underside: {:?}",
            zs(&u2)
        );
    }
}
