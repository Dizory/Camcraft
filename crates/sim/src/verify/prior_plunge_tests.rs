//! Pins of #7281: the plunge acquittal by the program ahead (`super`)
//! beside a wall. A feed descent whose disc is tangent to a wall that it
//! does not cut is acquitted when the earlier operation cleared the floor
//! under it; a descent that bites into the wall, or into a floor that no
//! earlier operation cleared, keeps its conviction. Our own fixtures: a
//! made-up block on a 0.75 mm lattice, the cell of the #7281 job.

use super::*;
use crate::cl::Move;
use crate::geometry::Point3;
use crate::stock_sim::Dexel;

/// The tool radius of the #7281 job (a 12 mm end mill).
const R: f64 = 6.0;
/// The stepdown of the #7281 floor pass.
const STEP: f64 = 0.6;

/// A rapid over the station `(x, 0)`, then a feed plunge Z 22 -> 10.5.
fn dive_at(x: f64) -> Toolpath {
    let mv = |kind, a: f64, b: f64| Move {
        rotary: None,
        kind,
        from: Point3::new(x, 0.0, a),
        to: Point3::new(x, 0.0, b),
        feed: if kind == MoveKind::Rapid { None } else { Some(80.0) },
        arc: None,
        axis: None,
    };
    Toolpath {
        moves: vec![mv(MoveKind::Rapid, 30.0, 22.0), mv(MoveKind::Plunge, 22.0, 10.5)],
        cycles: Vec::new(),
        notes: Vec::new(),
        comps: Vec::new(),
        threads: Vec::new(),
        probes: Vec::new(),
        breaks: Vec::new(),
        plasma: None,
        skipped: 0,
    }
}

/// A 120 x 80 block, top Z 20, on a 0.75 mm lattice. A wall stands at
/// x < 30, on a cell edge. With `cleared`, an earlier operation cut the
/// floor right of the wall to Z 10.127, and the column whose edge meets
/// the wall face keeps the wall height - the reading of the #7281 job's
/// grid beside its island.
fn walled(cleared: bool) -> Dexel {
    let mut d = match Dexel::block(-60.0, -40.0, 60.0, 40.0, 20.0, 0.75) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    if cleared {
        for iy in 0..d.ny {
            for ix in 0..d.nx {
                let c = d.center(ix, iy);
                if c.x > 30.75
                    && let Some(k) = d.col(c)
                {
                    d.lower(k, 10.127);
                }
            }
        }
    }
    d
}

fn named() -> Vec<Warning> {
    vec![Warning::PlungeTooDeep { at: 1, mm: 9.5, limit_mm: STEP }]
}

#[test]
fn a_feed_plunge_tangent_to_a_wall_it_does_not_cut_is_acquitted() {
    // The disc stops 0.01 mm short of the wall face (x = 30), as the
    // #7281 entries do. Every column wholly under it was cleared to
    // Z 10.127; only the column that straddles the face stands at Z 20.
    let mut w = named();
    acquit_plunge_by_prior(&dive_at(30.0 + R - 0.01), &Columns::of_grid(&walled(true)), R, 1e-3, &mut w);
    assert!(w.is_empty(), "a tangent plunge over a cleared floor: {w:?}");
}

#[test]
fn a_feed_plunge_that_bites_half_a_millimetre_into_the_wall_stays_named() {
    let mut w = named();
    acquit_plunge_by_prior(&dive_at(30.0 + R - 0.5), &Columns::of_grid(&walled(true)), R, 1e-3, &mut w);
    assert_eq!(w, named(), "the disc cuts 0.5 mm of the wall");
}

#[test]
fn a_feed_plunge_beside_the_wall_into_uncut_stock_stays_named() {
    // The same tangent station, but no earlier operation cut the floor.
    let mut w = named();
    acquit_plunge_by_prior(&dive_at(30.0 + R - 0.01), &Columns::of_grid(&walled(false)), R, 1e-3, &mut w);
    assert_eq!(w, named(), "the floor under the disc is uncut");
}
