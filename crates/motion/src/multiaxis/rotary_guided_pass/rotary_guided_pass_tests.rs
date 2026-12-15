//! The steep-end stop of Rotary Guided (#7176), read on its own over
//! plain radius rows: a step the pass never comes back from ends the
//! pass at the last station before it, at either end of the row; a
//! step the pass comes back from (a flute or a flight) is kept for the
//! jump guard to refuse; a NaN radius is no step; an axis crossing
//! ends the pass only at a bare end of the row and only past a kept
//! station. Every jump left in the kept range is one the pass comes
//! back from - the stop never hides one the guard refused before.
//!
//! Provenance: our own rows of numbers.

use super::*;

/// The ball radius of these rows, and their grid: half a radius apart.
const R: f64 = 2.0;

fn grid(n: usize) -> Vec<f64> {
    (0..n).map(|j| j as f64).collect()
}

fn read(rho: &[Option<f64>]) -> (Range<usize>, Vec<Stop>) {
    stop_at_steps(R, &grid(rho.len()), rho, &vec![false; rho.len()], 1)
}

fn solid(rho: &[f64]) -> Vec<Option<f64>> {
    rho.iter().map(|&q| Some(q)).collect()
}

/// Every jump over `R` inside `keep` is one the pass comes back from.
fn only_crossings_kept(rho: &[Option<f64>], keep: &Range<usize>) -> bool {
    keep.clone().zip(keep.clone().skip(1)).all(|(i, j)| match (rho[i], rho[j]) {
        (Some(a), Some(b)) if (b - a).abs() > R => {
            let top = a.max(b);
            let low: Vec<usize> = if b < a { (j..rho.len()).collect() } else { (0..=i).collect() };
            low.iter().any(|&l| rho[l].is_some_and(|q| q >= top - R))
        }
        _ => true,
    })
}

#[test]
fn a_flat_row_keeps_every_station_and_stops_nowhere() {
    let rho = solid(&[12.0; 8]);
    assert_eq!(read(&rho), (0..8, vec![]));
}

#[test]
fn a_drop_the_pass_never_comes_back_from_stops_it_before_the_drop() {
    // The body at 12, then the steep face down to the axis.
    let rho = solid(&[12.0, 12.0, 12.0, 12.0, 8.0, 5.0, 3.0]);
    let (keep, stops) = read(&rho);
    assert_eq!(keep, 0..4);
    assert_eq!(stops, vec![Stop { k: 1, v: 3.0, h: 4.0, axis: false }]);
}

#[test]
fn a_rise_from_a_low_start_stops_the_pass_at_the_first_station_past_it() {
    // A spigot at 6 under the start of the row, then the body at 12.
    let rho = solid(&[6.0, 6.0, 6.0, 12.0, 12.0, 12.0]);
    let (keep, stops) = read(&rho);
    assert_eq!(keep, 3..6);
    assert_eq!(stops, vec![Stop { k: 1, v: 3.0, h: 6.0, axis: false }]);
}

#[test]
fn a_flute_the_pass_comes_back_from_is_kept_for_the_guard() {
    // Land at 10, a root at 7 between radial walls, the land again.
    let rho = solid(&[10.0, 10.0, 7.0, 7.0, 7.0, 10.0, 10.0]);
    assert_eq!(read(&rho), (0..7, vec![]));
    // A flight: the land rises out of the root and drops back to it.
    let rho = solid(&[7.0, 7.0, 10.0, 10.0, 7.0, 7.0, 10.0, 10.0, 7.0]);
    let (keep, _) = read(&rho);
    assert!(keep.contains(&4) && keep.contains(&5), "the root between two flights is kept: {keep:?}");
    assert!(only_crossings_kept(&rho, &keep));
}

#[test]
fn a_flute_before_a_steep_end_is_kept_and_only_the_end_is_stopped() {
    let rho = solid(&[10.0, 7.0, 7.0, 10.0, 10.0, 6.0, 3.0]);
    let (keep, stops) = read(&rho);
    assert_eq!(keep, 0..5);
    assert_eq!(stops.len(), 1);
    assert!(only_crossings_kept(&rho, &keep));
}

#[test]
fn a_drop_that_comes_back_within_a_ball_radius_is_no_end() {
    // Down 2.5 (more than R), then back up to 10.5: within R of the top.
    let rho = solid(&[12.0, 12.0, 9.5, 9.5, 10.5]);
    assert_eq!(read(&rho).0, 0..5);
    // Back up only to 9.9: more than R under the top - an end.
    let rho = solid(&[12.0, 12.0, 9.5, 9.5, 9.9]);
    assert_eq!(read(&rho).0, 0..2);
}

#[test]
fn a_nan_radius_is_no_step_and_stays_for_the_guard() {
    let rho = solid(&[12.0, 12.0, f64::NAN, 3.0, 3.0]);
    let (keep, stops) = read(&rho);
    assert!(keep.contains(&2), "the NaN station is kept: {keep:?}");
    assert!(stops.is_empty());
}

#[test]
fn air_inside_the_row_is_no_step() {
    // Two bars of different radius with air between: both are cut.
    let rho = vec![Some(12.0), Some(12.0), None, None, Some(6.0), Some(6.0)];
    assert_eq!(read(&rho), (0..6, vec![]));
}

#[test]
fn an_axis_crossing_at_a_bare_end_stops_the_pass_at_the_last_kept_station() {
    // The face rides down within the jump law, then the ball would cross.
    let rho = vec![Some(12.0), Some(10.5), Some(9.0), None, None, None, None];
    let over = [false, false, false, false, true, true, false];
    let (keep, stops) = stop_at_steps(R, &grid(7), &rho, &over, 3);
    assert_eq!(keep, 0..4);
    assert_eq!(stops, vec![Stop { k: 3, v: 2.0, h: 0.0, axis: true }]);
    // The same at the start of the row.
    let rho: Vec<Option<f64>> = rho.into_iter().rev().collect();
    let over: Vec<bool> = over.into_iter().rev().collect();
    let (keep, stops) = stop_at_steps(R, &grid(7), &rho, &over, 3);
    assert_eq!(keep, 3..7);
    assert_eq!(stops, vec![Stop { k: 3, v: 4.0, h: 0.0, axis: true }]);
}

#[test]
fn an_axis_crossing_with_the_part_past_it_or_alone_is_kept_to_be_refused() {
    // The part goes on past the crossing: a neck thinner than the ball.
    let rho = vec![Some(12.0), Some(12.0), None, Some(12.0), Some(12.0)];
    let over = [false, false, true, false, false];
    assert_eq!(stop_at_steps(R, &grid(5), &rho, &over, 1).0, 0..5);
    // A row of crossings and air: nothing kept before them.
    let rho = vec![None; 4];
    let over = [true, true, false, true];
    assert_eq!(stop_at_steps(R, &grid(4), &rho, &over, 1).0, 0..4);
}
