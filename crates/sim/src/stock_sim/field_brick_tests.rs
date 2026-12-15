//! #5263's equivalence pin: the block walk and the entry bound write
//! what the reference walk (every cell of a mixed brick, every entry
//! searched) writes - every cut, entry and full count bit for bit -
//! for a turning groove and for every upright and posed tool solid,
//! and they do less work doing it.
//! Provenance: our own fixtures (the laid bar and ring groove of the
//! rotary parity suite, a block), cut through `Stock`'s own arms.

use super::super::backend::Stock;
use super::super::cut::SimOp;
use super::super::{Backend, FIELD_BAND};
use super::*;
use crate::cl::{ArcMove, Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::stock::{stock_mesh, StockShape};
use crate::verify::RotaryAxis;

/// The two stocks' fields: the walk under test and the reference.
fn fields<'a>(a: &'a Stock, b: &'a Stock) -> (&'a SdfField, &'a SdfField) {
    match (a.field(), b.field()) {
        (Some(x), Some(y)) => (x, y),
        _ => panic!("field stocks"),
    }
}

fn reference(s: &mut Stock) {
    match s {
        Stock::Field(f) => f.cost.reference = true,
        Stock::Column(_) => panic!("a field stock"),
    }
}

/// Every cut, up and down entry, full count, dirty brick and the
/// bounded flag, bit for bit.
fn assert_same(label: &str, a: &SdfField, b: &SdfField) {
    for (name, la, lb) in [("cut", &a.cuts, &b.cuts), ("up", &a.cut_ups, &b.cut_ups), ("down", &a.cut_downs, &b.cut_downs)] {
        assert_eq!(la.len(), lb.len(), "{label}: {name} layer brick count");
        for (k, va) in la.iter() {
            let vb = lb.get(k).unwrap_or_else(|| panic!("{label}: {name} brick {k:?} missing from the reference"));
            for (n, (x, y)) in va.iter().zip(vb.iter()).enumerate() {
                assert_eq!(x.to_bits(), y.to_bits(), "{label}: {name} brick {k:?} cell {n}: {x} vs reference {y}");
            }
        }
    }
    assert_eq!(a.cost.full, b.cost.full, "{label}: full counts");
    assert_eq!(a.cost.dirty, b.cost.dirty, "{label}: dirty bricks");
    assert_eq!(a.bounded_cuts, b.bounded_cuts, "{label}: bounded flag");
}

fn mv(from: Point3, to: Point3, axis: Option<[f64; 3]>) -> Move {
    Move { rotary: None, kind: MoveKind::Feed, from, to, feed: Some(300.0), arc: None, axis }
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The rotary parity suite's laid bar (radius 10, x in 0..30) and a
/// ball riding a half-ring groove, the pose radial at every station.
fn groove(reference_walk: bool) -> Stock {
    let standing = stock_mesh(&StockShape::Cylinder { diameter: 20.0, height: 30.0 }).expect("the bar meshes");
    let s = |q: Point3| Point3::new(q.z, q.x, q.y);
    let laid: Vec<Triangle> = standing.iter().map(|t| Triangle::new(s(t.a), s(t.b), s(t.c))).collect();
    let mut stock = Stock::from_facets(Backend::Field { band: FIELD_BAND }, &laid, 0.5).expect("the laid bar");
    if reference_walk {
        reference(&mut stock);
    }
    let at = |deg: f64| {
        let (sn, c) = f64::to_radians(deg).sin_cos();
        (p(15.0, 5.0 * sn, 5.0 * c), [0.0, sn, c])
    };
    let moves: Vec<Move> = (0..10)
        .map(|k| {
            let ((a, _), (b, pose)) = (at(-75.0 + 15.0 * k as f64), at(-60.0 + 15.0 * k as f64));
            mv(a, b, Some(pose))
        })
        .collect();
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let op = [SimOp { moves: &moves, radius: 3.0, ball: true, cone: None, corner: None }];
    stock.simulate_rotary(&op, &ax, 1e-3).expect("the groove cuts");
    stock
}

#[test]
fn the_block_walk_writes_what_the_cell_walk_writes_on_a_turning_groove() {
    let (a, b) = (groove(false), groove(true));
    let (fa, fb) = fields(&a, &b);
    assert_same("groove", fa, fb);
    let (sa, sb) = (fa.cut_stats(), fb.cut_stats());
    assert!(sb.cells_evaluated > 0 && sb.entry_searches > 0, "the reference did no work: {sb:?}");
    // The cost the issue measured: fewer cells evaluated, fewer entries searched.
    assert!(4 * sa.cells_evaluated <= 3 * sb.cells_evaluated, "cells: block walk {sa:?} vs reference {sb:?}");
    assert!(4 * sa.entry_searches <= 3 * sb.entry_searches, "entry searches: block walk {sa:?} vs reference {sb:?}");
}

/// A block cut by every upright and posed solid the walk sees: flat
/// (level, plunge, oblique: closed form and golden section), ball,
/// bull nose, taper, an upright XY arc and a tilted flat.
fn tools(reference_walk: bool) -> Stock {
    let mut stock = Stock::block(Backend::Field { band: FIELD_BAND }, 0.0, 0.0, 20.0, 20.0, 0.0, 0.5).expect("the block");
    if reference_walk {
        reference(&mut stock);
    }
    let lean = Some([0.3, 0.0, 0.954]);
    let flat = vec![
        mv(p(2.0, 2.0, -1.0), p(18.0, 2.0, -1.0), None),
        mv(p(18.0, 2.0, -1.0), p(18.0, 2.0, -3.0), None),
        mv(p(18.0, 2.0, -3.0), p(4.0, 9.0, -2.0), None),
        mv(p(3.0, 15.0, -1.5), p(16.0, 17.0, -2.5), lean),
    ];
    let ball = vec![mv(p(2.0, 6.0, -0.5), p(18.0, 12.0, -3.0), None), mv(p(18.0, 12.0, -3.0), p(10.0, 18.0, -1.0), lean)];
    let mut arc = mv(p(14.0, 10.0, -2.0), p(10.0, 14.0, -2.0), None);
    arc.arc = Some(ArcMove::xy(Point2::new(10.0, 10.0), true));
    let ops = [
        SimOp { moves: &flat, radius: 3.0, ball: false, cone: None, corner: None },
        SimOp { moves: &ball, radius: 2.0, ball: true, cone: None, corner: None },
        SimOp { moves: &flat[2..], radius: 3.0, ball: false, cone: None, corner: Some(1.0) },
        SimOp { moves: &ball, radius: 3.0, ball: false, cone: Some(1.0), corner: None },
        SimOp { moves: std::slice::from_ref(&arc), radius: 2.5, ball: false, cone: None, corner: None },
    ];
    stock.simulate(&ops).expect("the tools cut");
    stock
}

#[test]
fn the_block_walk_writes_what_the_cell_walk_writes_for_every_upright_and_posed_tool() {
    let (a, b) = (tools(false), tools(true));
    let (fa, fb) = fields(&a, &b);
    assert_same("tools", fa, fb);
    let (sa, sb) = (fa.cut_stats(), fb.cut_stats());
    assert!(sa.cells_evaluated < sb.cells_evaluated, "cells: block walk {sa:?} vs reference {sb:?}");
}

#[test]
fn the_entry_bound_skips_only_an_entry_the_layer_keeps() {
    let cell = 0.5;
    // No entry yet: any search result lowers it.
    assert!(!entry_cannot_lower(f64::NAN, 0.3, 0.0, cell));
    // An entry at the center: nothing lowers it.
    assert!(entry_cannot_lower(0.0, 1e-12, 0.0, cell));
    // An entry below the bound phi - residual: kept.
    assert!(entry_cannot_lower(0.1, 0.2, 0.05, cell));
    // An entry the search might undercut: searched.
    assert!(!entry_cannot_lower(0.1, 0.12, 0.05, cell));
    assert!(!entry_cannot_lower(0.2, 0.2, 0.0, cell), "the slack keeps a tie searched");
}
