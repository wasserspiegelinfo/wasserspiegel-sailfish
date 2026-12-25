//! Time-series slicing, downsampling, and gauge/chart context helpers.

use crate::domain::MeasurementPoint;
use crate::models::StationCharacteristic;

const GAUGE_HEIGHT_SHORTNAMES: &[&str] = &[
    "NNW", "NW", "MNW", "MW", "MHW", "HHW", "HW", "HSW", "M_I", "M_II", "GLW",
];

#[derive(Debug, Clone, PartialEq)]
pub struct ChartThreshold {
    pub shortname: String,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartWindow {
    pub min: f64,
    pub max: f64,
    pub thresholds: Vec<ChartThreshold>,
}

/// Shared gauge-height classifier: case-insensitive allowlist, never depth
/// (`Tu*`) or unknown shortnames, and only matching non-empty units.
pub fn is_gauge_height_characteristic(shortname: &str, unit: &str, expected_unit: &str) -> bool {
    let short = shortname.trim().to_ascii_uppercase();
    if short.starts_with("TU") {
        return false;
    }
    if !GAUGE_HEIGHT_SHORTNAMES.contains(&short.as_str()) {
        return false;
    }
    let unit = unit.trim();
    let expected = expected_unit.trim();
    !unit.is_empty() && !expected.is_empty() && unit.eq_ignore_ascii_case(expected)
}

/// Deterministic contextual chart axis and threshold selection.
///
/// Returns `None` when no graph should be rendered (fewer than two finite
/// observations or invalid series bounds). `series_min`/`series_max` are the
/// observed series bounds; thresholds are gauge-height, unit-compatible and
/// within one padded span of the series.
pub fn station_chart_window(
    observations: &[MeasurementPoint],
    series_min: f64,
    series_max: f64,
    unit: &str,
    characteristics: &[StationCharacteristic],
) -> Option<ChartWindow> {
    let finite_count = observations.iter().filter(|p| p.value.is_finite()).count();
    if finite_count < 2
        || !series_min.is_finite()
        || !series_max.is_finite()
        || series_min > series_max
    {
        return None;
    }

    let floor = if unit.trim().eq_ignore_ascii_case("cm") {
        20.0
    } else {
        1.0
    };
    let span = (series_max - series_min).max(floor);
    let context_min = series_min - span;
    let context_max = series_max + span;

    let mut thresholds: Vec<ChartThreshold> = characteristics
        .iter()
        .filter(|c| {
            c.value.is_finite()
                && is_gauge_height_characteristic(&c.shortname, &c.unit, unit)
                && c.value >= context_min
                && c.value <= context_max
        })
        .map(|c| ChartThreshold {
            shortname: c.shortname.clone(),
            value: c.value,
        })
        .collect();
    thresholds.sort_by(|a, b| a.value.total_cmp(&b.value));

    let (mut lo, mut hi) = (series_min, series_max);
    for t in &thresholds {
        lo = lo.min(t.value);
        hi = hi.max(t.value);
    }
    let padding = 0.10 * span;
    Some(ChartWindow {
        min: lo - padding,
        max: hi + padding,
        thresholds,
    })
}

/// Return the points within the last `hours_back` before the newest
/// sample (not before "now" - so stale caches still render correctly),
/// downsampled to at most `max_points` via stride sampling that always
/// keeps the first and last sample.
pub fn slice_series(
    history: &[MeasurementPoint],
    hours_back: i64,
    max_points: usize,
) -> Vec<MeasurementPoint> {
    if history.is_empty() || max_points == 0 {
        return Vec::new();
    }
    if max_points == 1 {
        return vec![history[history.len() - 1]];
    }

    let hours_back = hours_back.max(1);
    let cutoff = history[history.len() - 1].timestamp_ms - hours_back * 3_600_000;
    let start = history.partition_point(|p| p.timestamp_ms < cutoff);
    let window = &history[start..];
    if window.len() <= max_points {
        return window.to_vec();
    }

    let step = (window.len() - 1) as f64 / (max_points - 1) as f64;
    let mut out: Vec<MeasurementPoint> = Vec::with_capacity(max_points);
    for i in 0..max_points {
        let idx = ((i as f64) * step).round() as usize;
        let idx = idx.min(window.len() - 1);
        let point = window[idx];
        if out.last().map(|p| p.timestamp_ms) != Some(point.timestamp_ms) {
            out.push(point);
        }
    }
    out
}

/// Min/max of a series, with a guard against degenerate flat lines.
pub fn value_range(series: &[MeasurementPoint]) -> (f64, f64) {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for p in series {
        if p.value.is_finite() {
            min = min.min(p.value);
            max = max.max(p.value);
        }
    }
    if !min.is_finite() || !max.is_finite() {
        return (0.0, 1.0);
    }
    if (max - min).abs() < f64::EPSILON {
        return (min - 1.0, max + 1.0);
    }
    (min, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(n: usize, start_ms: i64, step_ms: i64) -> Vec<MeasurementPoint> {
        (0..n)
            .map(|i| MeasurementPoint {
                timestamp_ms: start_ms + (i as i64) * step_ms,
                value: i as f64,
            })
            .collect()
    }

    #[test]
    fn slicing_by_hours() {
        // hourly points, 48 of them; window is [latest-24h, latest] -> 25 points
        let s = series(48, 0, 3_600_000);
        let out = slice_series(&s, 24, 1000);
        assert_eq!(out.len(), 25);
        assert_eq!(out[0].timestamp_ms, 23 * 3_600_000);
        assert_eq!(out.last().unwrap().timestamp_ms, 47 * 3_600_000);
    }

    #[test]
    fn downsampling_keeps_endpoints() {
        let s = series(960, 0, 900_000); // 15-min interval, 10 days
        let out = slice_series(&s, 24 * 10, 200);
        assert!(out.len() <= 200);
        assert_eq!(out[0].timestamp_ms, 0);
        assert_eq!(out.last().unwrap().timestamp_ms, 959 * 900_000);
        // strictly increasing timestamps
        assert!(out
            .windows(2)
            .all(|w| w[0].timestamp_ms < w[1].timestamp_ms));
    }

    #[test]
    fn no_resample_when_small() {
        let s = series(10, 0, 1);
        let out = slice_series(&s, 24, 200);
        assert_eq!(out.len(), 10);
    }

    #[test]
    fn degenerate_max_points() {
        let s = series(10, 0, 1);
        assert!(slice_series(&s, 24, 0).is_empty());
        let one = slice_series(&s, 24, 1);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].timestamp_ms, s[9].timestamp_ms);
    }

    #[test]
    fn non_positive_hours_clamped() {
        let s = series(48, 0, 3_600_000);
        // 0 or negative hours must not swallow the whole series
        let out = slice_series(&s, 0, 1000);
        assert_eq!(out.len(), 2); // [latest-1h, latest]
        assert!(!slice_series(&s, -5, 1000).is_empty());
    }

    #[test]
    fn flat_range_guard() {
        let s = vec![
            MeasurementPoint {
                timestamp_ms: 0,
                value: 5.0,
            },
            MeasurementPoint {
                timestamp_ms: 1,
                value: 5.0,
            },
        ];
        let (min, max) = value_range(&s);
        assert!(min < 5.0 && max > 5.0);
    }

    fn samples(values: &[f64]) -> Vec<MeasurementPoint> {
        values
            .iter()
            .enumerate()
            .map(|(i, value)| MeasurementPoint {
                timestamp_ms: i as i64,
                value: *value,
            })
            .collect()
    }

    fn characteristic(shortname: &str, unit: &str, value: f64) -> StationCharacteristic {
        StationCharacteristic {
            shortname: shortname.to_string(),
            longname: String::new(),
            unit: unit.to_string(),
            value,
            occurrences: Vec::new(),
            timespan_start: None,
            timespan_end: None,
            valid_from: None,
        }
    }

    fn mannheim_characteristics() -> Vec<StationCharacteristic> {
        vec![
            characteristic("GlW", "cm", 155.0),
            characteristic("HHW", "cm", 917.0),
            characteristic("HSW", "cm", 760.0),
            characteristic("HW", "cm", 836.0),
            characteristic("MHW", "cm", 644.0),
            characteristic("MNW", "cm", 132.0),
            characteristic("MW", "cm", 293.0),
            characteristic("M_I", "cm", 650.0),
            characteristic("M_II", "cm", 760.0),
            characteristic("NNW", "cm", 85.0),
            characteristic("NW", "cm", 85.0),
            characteristic("TuGLW", "cm", 210.0),
        ]
    }

    #[test]
    fn gauge_height_classifier_is_case_insensitive_and_excludes_depth() {
        for name in [
            "NNW", "nw", "Mnw", "mW", "MHW", "hhw", "HW", "hsw", "m_i", "M_II", "GlW",
        ] {
            assert!(
                is_gauge_height_characteristic(name, "cm", "cm"),
                "{name} should be gauge height"
            );
            assert!(is_gauge_height_characteristic(name, "CM", "cm"));
            assert!(!is_gauge_height_characteristic(name, "m", "cm"));
            assert!(!is_gauge_height_characteristic(name, "", "cm"));
        }
        for name in ["TuGLW", "TuRNW", "tufoo", "GLW_DEPTH", "unbekannt", ""] {
            assert!(
                !is_gauge_height_characteristic(name, "cm", "cm"),
                "{name} should not be gauge height"
            );
        }
        assert!(!is_gauge_height_characteristic("MNW", "cm", ""));
        assert!(is_gauge_height_characteristic(" MNW ", " cm ", " CM "));
    }

    #[test]
    fn mannheim_window_includes_only_nearby_thresholds() {
        let obs = samples(&[198.0, 230.0, 274.0]);
        let window =
            station_chart_window(&obs, 198.0, 274.0, "cm", &mannheim_characteristics()).unwrap();
        let names: Vec<&str> = window
            .thresholds
            .iter()
            .map(|t| t.shortname.as_str())
            .collect();
        assert_eq!(names, vec!["MNW", "GlW", "MW"]);
        assert_eq!(
            window
                .thresholds
                .iter()
                .map(|t| t.value)
                .collect::<Vec<_>>(),
            vec![132.0, 155.0, 293.0]
        );
        // span = 76, padding = 7.6
        assert!((window.min - (132.0 - 7.6)).abs() < 1e-9);
        assert!((window.max - (293.0 + 7.6)).abs() < 1e-9);
    }

    #[test]
    fn chart_window_floor_and_padding_for_flat_or_short_series() {
        let obs = samples(&[200.0, 202.0]);
        let chars = vec![
            characteristic("MNW", "cm", 190.0),
            characteristic("MW", "cm", 230.0),
        ];
        let window = station_chart_window(&obs, 200.0, 202.0, "cm", &chars).unwrap();
        assert_eq!(window.thresholds.len(), 1);
        assert_eq!(window.thresholds[0].shortname, "MNW");
        // floor span 20 -> context [-?]: 200-20=180..222; padding 2
        assert!((window.min - 188.0).abs() < 1e-9);
        assert!((window.max - 204.0).abs() < 1e-9);

        let flat = samples(&[5.0, 5.0]);
        let window = station_chart_window(&flat, 5.0, 5.0, "cm", &[]).unwrap();
        assert!(window.thresholds.is_empty());
        assert!((window.min - 3.0).abs() < 1e-9);
        assert!((window.max - 7.0).abs() < 1e-9);
    }

    #[test]
    fn non_cm_units_use_smaller_floor() {
        let obs = samples(&[10.0, 10.0]);
        let chars = vec![characteristic("MNW", "m", 9.5)];
        let window = station_chart_window(&obs, 10.0, 10.0, "m", &chars).unwrap();
        assert_eq!(window.thresholds.len(), 1);
        // floor span 1, context 9..11, padding 0.1
        assert!((window.min - 9.4).abs() < 1e-9);
        assert!((window.max - 10.1).abs() < 1e-9);
    }

    #[test]
    fn chart_window_excludes_far_extremes_and_invalid_thresholds() {
        let obs = samples(&[200.0, 250.0]);
        let chars = vec![
            characteristic("HHW", "cm", 917.0),
            characteristic("HSW", "cm", 760.0),
            characteristic("TuGLW", "cm", 210.0),
            characteristic("TuRNW", "cm", 220.0),
            characteristic("MNW", "m", 205.0),
            characteristic("UNKNOWN", "cm", 210.0),
            characteristic("MW", "cm", 220.0),
        ];
        let window = station_chart_window(&obs, 200.0, 250.0, "cm", &chars).unwrap();
        assert_eq!(window.thresholds.len(), 1);
        assert_eq!(window.thresholds[0].shortname, "MW");
        assert_eq!(window.thresholds[0].value, 220.0);
    }

    #[test]
    fn chart_window_keeps_duplicates_and_sorts_stably() {
        let obs = samples(&[100.0, 200.0]);
        let chars = vec![
            characteristic("MW", "cm", 180.0),
            characteristic("M_I", "cm", 150.0),
            characteristic("HSW", "cm", 180.0),
            characteristic("M_II", "cm", 180.0),
        ];
        let window = station_chart_window(&obs, 100.0, 200.0, "cm", &chars).unwrap();
        assert_eq!(
            window
                .thresholds
                .iter()
                .map(|t| (t.shortname.as_str(), t.value))
                .collect::<Vec<_>>(),
            vec![
                ("M_I", 150.0),
                ("MW", 180.0),
                ("HSW", 180.0),
                ("M_II", 180.0)
            ]
        );
    }

    #[test]
    fn chart_window_requires_two_finite_points_and_valid_bounds() {
        let one = samples(&[100.0]);
        assert!(station_chart_window(&one, 100.0, 100.0, "cm", &[]).is_none());
        let with_nan = samples(&[100.0, f64::NAN, f64::INFINITY]);
        assert!(station_chart_window(&with_nan, 100.0, 100.0, "cm", &[]).is_none());
        let two = samples(&[100.0, f64::NAN, 120.0]);
        assert!(station_chart_window(&two, 100.0, 120.0, "cm", &[]).is_some());
        let valid = samples(&[100.0, 120.0]);
        assert!(station_chart_window(&valid, f64::NAN, 120.0, "cm", &[]).is_none());
        assert!(station_chart_window(&valid, 130.0, 120.0, "cm", &[]).is_none());
        assert!(station_chart_window(&valid, 100.0, f64::INFINITY, "cm", &[]).is_none());
    }

    #[test]
    fn chart_window_handles_negative_and_zero_values() {
        let obs = samples(&[-5.0, 0.0]);
        let chars = vec![
            characteristic("MNW", "cm", -10.0),
            characteristic("MW", "cm", 0.0),
            characteristic("MHW", "cm", 50.0),
        ];
        let window = station_chart_window(&obs, -5.0, 0.0, "cm", &chars).unwrap();
        assert_eq!(
            window
                .thresholds
                .iter()
                .map(|t| t.value)
                .collect::<Vec<_>>(),
            vec![-10.0, 0.0]
        );
        assert!((window.min - (-10.0 - 2.0)).abs() < 1e-9);
        assert!((window.max - (0.0 + 2.0)).abs() < 1e-9);
    }
}
