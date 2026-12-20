//! Pure fan-curve math used by the editor.
//!
//! Curves are lists of points with strictly ascending temperatures; every
//! edit returns a new curve.

use crate::models::CurvePoint;

pub const MAX_TEMP: u8 = 100;
pub const MAX_SPEED: u8 = 100;

/// Moves a point to the requested position, keeping its temperature strictly
/// between its neighbors and both axes in range.
pub fn move_point(curve: &[CurvePoint], index: usize, temp: f64, speed: f64) -> Vec<CurvePoint> {
    let mut next = curve.to_vec();
    if index >= curve.len() {
        return next;
    }
    let lower = match index.checked_sub(1) {
        Some(previous) => curve[previous].temp.saturating_add(1),
        None => 0,
    };
    let upper = curve
        .get(index + 1)
        .map_or(MAX_TEMP, |following| following.temp.saturating_sub(1));
    next[index] = CurvePoint {
        temp: round_within(temp, lower, upper.max(lower)),
        speed: round_within(speed, 0, MAX_SPEED),
    };
    next
}

/// Inserts a point, nudging its temperature to the nearest free degree. The
/// curve is returned unchanged when every degree is taken.
pub fn add_point(curve: &[CurvePoint], temp: f64, speed: f64) -> Vec<CurvePoint> {
    let mut next = curve.to_vec();
    if let Some(temp) = free_temp(curve, round_within(temp, 0, MAX_TEMP)) {
        next.push(CurvePoint {
            temp,
            speed: round_within(speed, 0, MAX_SPEED),
        });
        next.sort_by_key(|point| point.temp);
    }
    next
}

/// Sets a point to exact values. Unlike [`move_point`] the point may cross its
/// neighbors: the curve is re-sorted, and a temperature that is already taken
/// is nudged to the nearest free degree.
pub fn set_point(curve: &[CurvePoint], index: usize, temp: f64, speed: f64) -> Vec<CurvePoint> {
    let mut rest = curve.to_vec();
    if index >= curve.len() {
        return rest;
    }
    rest.remove(index);
    add_point(&rest, temp, speed)
}

/// Removes a point; a curve always keeps at least one.
pub fn remove_point(curve: &[CurvePoint], index: usize) -> Vec<CurvePoint> {
    let mut next = curve.to_vec();
    if curve.len() > 1 && index < curve.len() {
        next.remove(index);
    }
    next
}

/// Fan speed at a temperature, interpolated linearly and rounded to a whole
/// percentage as fw-fanctrl does.
pub fn speed_at(curve: &[CurvePoint], temp: f64) -> f64 {
    let (Some(first), Some(last)) = (curve.first(), curve.last()) else {
        return 0.0;
    };
    if temp <= f64::from(first.temp) {
        return f64::from(first.speed);
    }
    for pair in curve.windows(2) {
        let [from_temp, to_temp] = [pair[0], pair[1]].map(|point| f64::from(point.temp));
        let [from_speed, to_speed] = [pair[0], pair[1]].map(|point| f64::from(point.speed));
        if temp <= to_temp {
            let ratio = (temp - from_temp) / (to_temp - from_temp);
            return (from_speed + ratio * (to_speed - from_speed)).round();
        }
    }
    f64::from(last.speed)
}

/// Sanity warnings for curves that stay slow when hot, or run flat out at idle
/// temperatures. They never block saving.
pub fn curve_warnings(curve: &[CurvePoint]) -> Vec<String> {
    let mut warnings = Vec::new();
    if curve.is_empty() {
        return warnings;
    }
    if speed_at(curve, 85.0) < 50.0 {
        warnings.push(
            "Fan speed stays below 50% at 85\u{b0}C; the system may overheat under sustained load."
                .to_owned(),
        );
    }
    if speed_at(curve, 40.0) >= 100.0 {
        warnings.push("Fan runs at 100% at idle temperatures; this will be loud.".to_owned());
    }
    warnings
}

/// The whole number in `min..=max` nearest to `value`, rounding halves up.
fn round_within(value: f64, min: u8, max: u8) -> u8 {
    (min..=max)
        .find(|&candidate| value < f64::from(candidate) + 0.5)
        .unwrap_or(max)
}

/// The unoccupied temperature closest to `target`, preferring the warmer one.
fn free_temp(curve: &[CurvePoint], target: u8) -> Option<u8> {
    (0..=MAX_TEMP)
        .flat_map(|offset| [target.checked_add(offset), target.checked_sub(offset)])
        .flatten()
        .find(|&temp| temp <= MAX_TEMP && curve.iter().all(|point| point.temp != temp))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(points: &[(u8, u8)]) -> Vec<CurvePoint> {
        points
            .iter()
            .map(|&(temp, speed)| CurvePoint { temp, speed })
            .collect()
    }

    fn curve() -> Vec<CurvePoint> {
        points(&[(0, 0), (60, 20), (85, 100)])
    }

    fn assert_speed(curve: &[CurvePoint], temp: f64, expected: f64) {
        let speed = speed_at(curve, temp);
        assert!(
            (speed - expected).abs() < f64::EPSILON,
            "speed at {temp} was {speed}, expected {expected}"
        );
    }

    #[test]
    fn move_point_moves_within_neighbor_bounds() {
        assert_eq!(
            move_point(&curve(), 1, 70.0, 40.0),
            points(&[(0, 0), (70, 40), (85, 100)])
        );
    }

    #[test]
    fn move_point_stays_strictly_between_neighbors() {
        assert_eq!(move_point(&curve(), 1, 0.0, 20.0)[1].temp, 1);
        assert_eq!(move_point(&curve(), 1, 90.0, 20.0)[1].temp, 84);
    }

    #[test]
    fn move_point_clamps_the_ends_to_the_axis_range() {
        assert_eq!(move_point(&curve(), 0, -10.0, -5.0), curve());
        assert_eq!(
            move_point(&curve(), 2, 200.0, 150.0),
            points(&[(0, 0), (60, 20), (100, 100)])
        );
    }

    #[test]
    fn move_point_rounds_to_the_nearest_whole_number() {
        assert_eq!(
            move_point(&curve(), 1, 64.7, 33.2)[1],
            CurvePoint {
                temp: 65,
                speed: 33
            }
        );
        assert_eq!(
            move_point(&curve(), 1, 64.5, 33.5)[1],
            CurvePoint {
                temp: 65,
                speed: 34
            }
        );
    }

    #[test]
    fn edits_ignore_an_invalid_index() {
        assert_eq!(move_point(&curve(), 9, 50.0, 50.0), curve());
        assert_eq!(set_point(&curve(), 9, 50.0, 50.0), curve());
        assert_eq!(remove_point(&curve(), 42), curve());
    }

    #[test]
    fn set_point_sets_exact_values() {
        assert_eq!(
            set_point(&curve(), 1, 65.0, 35.0),
            points(&[(0, 0), (65, 35), (85, 100)])
        );
    }

    #[test]
    fn set_point_reorders_when_crossing_other_points() {
        assert_eq!(
            set_point(&curve(), 1, 95.0, 100.0),
            points(&[(0, 0), (85, 100), (95, 100)])
        );
    }

    #[test]
    fn set_point_nudges_instead_of_colliding() {
        assert_eq!(
            set_point(&curve(), 1, 85.0, 50.0),
            points(&[(0, 0), (85, 100), (86, 50)])
        );
    }

    #[test]
    fn set_point_clamps_out_of_range_values() {
        assert_eq!(
            set_point(&curve(), 1, 200.0, -10.0),
            points(&[(0, 0), (85, 100), (100, 0)])
        );
    }

    #[test]
    fn add_point_inserts_in_order() {
        assert_eq!(
            add_point(&curve(), 30.0, 10.0),
            points(&[(0, 0), (30, 10), (60, 20), (85, 100)])
        );
    }

    #[test]
    fn add_point_nudges_to_the_nearest_free_temperature() {
        assert_eq!(add_point(&curve(), 60.0, 50.0)[2].temp, 61);
        let top = points(&[(99, 90), (100, 100)]);
        assert_eq!(add_point(&top, 100.0, 50.0)[0].temp, 98);
    }

    #[test]
    fn add_point_leaves_a_full_curve_alone() {
        let full: Vec<_> = (0..=MAX_TEMP)
            .map(|temp| CurvePoint { temp, speed: 50 })
            .collect();
        assert_eq!(add_point(&full, 50.0, 50.0), full);
    }

    #[test]
    fn remove_point_keeps_the_last_one() {
        assert_eq!(remove_point(&curve(), 1), points(&[(0, 0), (85, 100)]));
        let single = points(&[(0, 0)]);
        assert_eq!(remove_point(&single, 0), single);
    }

    #[test]
    fn speed_at_interpolates_and_rounds() {
        assert_speed(&curve(), 72.5, 60.0);
        assert_speed(&curve(), 61.0, 23.0);
    }

    #[test]
    fn speed_at_is_flat_outside_the_curve() {
        assert_speed(&curve(), -20.0, 0.0);
        assert_speed(&curve(), 99.0, 100.0);
        assert_speed(&[], 50.0, 0.0);
    }

    #[test]
    fn sane_and_empty_curves_have_no_warnings() {
        assert_eq!(curve_warnings(&curve()), Vec::<String>::new());
        assert_eq!(curve_warnings(&[]), Vec::<String>::new());
    }

    #[test]
    fn warns_when_slow_at_high_temperature() {
        assert_eq!(
            curve_warnings(&points(&[(0, 0), (100, 30)])),
            ["Fan speed stays below 50% at 85°C; the system may overheat under sustained load."]
        );
    }

    #[test]
    fn warns_when_flat_out_at_idle() {
        assert_eq!(
            curve_warnings(&points(&[(0, 100)])),
            ["Fan runs at 100% at idle temperatures; this will be loud."]
        );
    }
}
