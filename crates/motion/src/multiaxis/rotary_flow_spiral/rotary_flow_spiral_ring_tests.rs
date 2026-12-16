//! The #7388 edge rings' unit pins: which edges a band rings, and that
//! the rings only add a revolution at each end - the wind between them
//! is the bare wind, station for station.

use super::super::rotary_flow_pass::boxes_of;
use super::super::rotary_flow_unwrap::basis;
use super::rotary_flow_spiral_tests::{ax, cylinder, ring};
use super::*;

/// No ring on either edge: the bare wind the module's other pins read.
pub(super) const NO_RINGS: EdgeRings = EdgeRings { entry: false, exit: false };

#[test]
fn only_a_two_edge_band_rings_and_a_later_band_rings_its_exit_only() {
    assert_eq!(EdgeRings::of(false, 0), EdgeRings { entry: true, exit: true });
    assert_eq!(EdgeRings::of(false, 1), EdgeRings { entry: false, exit: true });
    assert_eq!(EdgeRings::of(true, 0), NO_RINGS);
}

#[test]
fn the_rings_ride_each_guide_and_leave_the_wind_unchanged() {
    let b = basis(&ax()).expect("the pin's basis");
    let facets = cylinder(48, 10.0, 2.0, 10.0);
    let boxes = boxes_of(&facets);
    let drop = RadialDrop::new(&facets, &ax(), 1.0).expect("the radial drop builds");
    let (a, e) = (ring(24, 10.0, 2.0), ring(24, 10.0, 10.0));
    for mirror in [false, true] {
        let wind = |rings| {
            spiral_band(&ax(), &b, &facets, &boxes, &a, &e, &drop, 0, 4, 4, 1e-6, 1.0, 0.01, mirror, rings)
                .expect("the full band's spiral walks")
                .centers
        };
        let (bare, ringed) = (wind(NO_RINGS), wind(EdgeRings::of(false, 0)));
        // The bare wind past its entry station is one unbroken run of
        // the ringed one, bit for bit: the rings are the only stations
        // added. (The walk does not repeat a handover station, so the
        // entry station itself is the entry ring's own last one.)
        let tail = &bare[1..];
        let at = ringed
            .windows(tail.len())
            .position(|w| w == tail)
            .expect("the bare wind is not a run of the ringed one - the interior moved");
        let (entry, exit) = (&ringed[..at], &ringed[at + tail.len()..]);
        let d = entry[entry.len() - 1] - bare[0];
        assert!(d.dot(d).sqrt() < 1e-9, "the entry ring does not end on the wind's entry station");
        // Each ring stands on its own guide's station and turns a whole
        // revolution about the axis.
        for (what, ring, v) in [("entry", entry, 2.0), ("exit", exit, 10.0)] {
            assert!(ring.len() > 4, "the {what} ring holds {} stations", ring.len());
            for &p in ring {
                let (pv, _, _) = cyl_of(&ax(), &b, p);
                assert!((pv - v).abs() < 1e-6, "an {what} ring station stands at {pv}, not {v}");
            }
        }
        let turn = |p: &[Point3]| {
            p.windows(2)
                .map(|w| {
                    let d = (w[1].y.atan2(w[1].x) - w[0].y.atan2(w[0].x)).rem_euclid(TAU);
                    if d > std::f64::consts::PI { d - TAU } else { d }
                })
                .sum::<f64>()
        };
        // The entry ring ends where the wind starts; the exit ring
        // starts where the wind ends: each walks the whole turn.
        let entry_run = entry.to_vec();
        let mut exit_run = vec![*bare.last().expect("a wind")];
        exit_run.extend_from_slice(exit);
        for (what, run) in [("entry", entry_run), ("exit", exit_run)] {
            let w = turn(&run).abs();
            assert!((w - TAU).abs() < 1e-6, "the {what} ring turned {w} rad, not one revolution");
        }
    }
}
