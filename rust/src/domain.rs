//! Processed, FFI-friendly domain types derived from API payloads.
//!
//! Missing numeric values are represented as `f64::NAN` in memory. Never
//! serialize these directly to JSON (serde turns NaN into null which cannot
//! deserialize back into f64); the cache converts them to/from `Option<f64>`.

use chrono::DateTime;

use crate::models::{ExternalId, Station, StationSummaryResponse};

/// One point of the level history, timestamp in epoch milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasurementPoint {
    pub timestamp_ms: i64,
    pub value: f64,
}

/// Fully processed dashboard payload for a single station.
#[derive(Debug, Clone)]
pub struct StationMetrics {
    pub station_id: String,
    pub station_name: String,
    pub water: String,
    pub km: f64,
    pub latitude: f64,
    pub longitude: f64,
    pub current_level: f64,
    /// Timestamp of the latest measurement (epoch ms), 0 when unavailable.
    pub measured_at_ms: i64,
    pub change_1day: f64,
    pub change_3day: f64,
    pub change_7day: f64,
    pub unit: String,
    pub history: Vec<MeasurementPoint>,
    /// Time this payload was fetched (epoch ms), used for offline/cache display.
    pub fetched_at_ms: i64,
}

/// Compact station descriptor for pickers, lists, and legacy migration.
#[derive(Debug, Clone, PartialEq)]
pub struct StationSummary {
    pub id: String,
    pub name: String,
    pub water: String,
    pub km: f64,
    pub latitude: f64,
    pub longitude: f64,
    pub external_ids: Vec<ExternalId>,
}

pub fn parse_timestamp_ms(ts: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(ts)
        .ok()
        .map(|dt| dt.timestamp_millis())
}

pub fn opt_f64(value: Option<f64>) -> f64 {
    value.unwrap_or(f64::NAN)
}

impl From<&Station> for StationSummary {
    fn from(s: &Station) -> Self {
        StationSummary {
            id: s.id.clone(),
            name: s.name.clone(),
            water: s.water.clone(),
            km: opt_f64(s.location.km),
            latitude: opt_f64(s.location.latitude),
            longitude: opt_f64(s.location.longitude),
            external_ids: s.external_ids.clone(),
        }
    }
}

fn trend_value(trend: Option<&crate::models::Trend>) -> f64 {
    trend.map(|t| t.value).unwrap_or(f64::NAN)
}

impl StationMetrics {
    pub fn from_summary(summary: &StationSummaryResponse, fetched_at_ms: i64) -> Self {
        let station = &summary.station;
        let wl = &summary.water_level;

        let mut history: Vec<MeasurementPoint> = wl
            .observations
            .iter()
            .filter_map(|o| {
                parse_timestamp_ms(&o.timestamp).map(|ts| MeasurementPoint {
                    timestamp_ms: ts,
                    value: o.value,
                })
            })
            .collect();
        history.sort_by_key(|p| p.timestamp_ms);

        let (current_level, measured_at_ms) = match wl.latest.as_ref() {
            Some(latest) => (
                latest.value,
                parse_timestamp_ms(&latest.timestamp).unwrap_or(0),
            ),
            None => (f64::NAN, 0),
        };

        StationMetrics {
            station_id: station.id.clone(),
            station_name: station.name.clone(),
            water: station.water.clone(),
            km: opt_f64(station.location.km),
            latitude: opt_f64(station.location.latitude),
            longitude: opt_f64(station.location.longitude),
            current_level,
            measured_at_ms,
            change_1day: trend_value(wl.trend.p1d.as_ref()),
            change_3day: trend_value(wl.trend.p3d.as_ref()),
            change_7day: trend_value(wl.trend.p7d.as_ref()),
            unit: if wl.unit.is_empty() {
                String::from("cm")
            } else {
                wl.unit.clone()
            },
            history,
            fetched_at_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::StationSummaryResponse;

    fn summary_json(latest: &str, trends: &str, observations: &str, location: &str) -> String {
        format!(
            r#"{{
                "station": {{"id":"rhein-mannheim","name":"MANNHEIM","water":"RHEIN",
                    "location":{location},
                    "external_ids":[{{"name":"pegelonline","id":"uuid-1"}}]}},
                "water_level": {{
                    "station_id":"rhein-mannheim","period":"P10D",
                    "start":"2026-12-09T00:00:00Z","end":"2026-12-19T00:00:00Z",
                    "unit":"cm","latest":{latest},"trend":{trends},
                    "observations":{observations}
                }}
            }}"#
        )
    }

    #[test]
    fn maps_full_summary() {
        let json = summary_json(
            r#"{"timestamp":"2026-12-19T15:00:00Z","value":220.0,"unit":"cm"}"#,
            r#"{"p1d":{"timestamp":"2026-12-19T15:00:00Z","value":-5.75,"unit":"cm","start_at":"2026-12-18T00:00:00Z","end_at":"2026-12-19T00:00:00Z"},
                "p3d":{"timestamp":"2026-12-19T15:00:00Z","value":-40.5,"unit":"cm"},
                "p7d":{"timestamp":"2026-12-19T15:00:00Z","value":-75.6,"unit":"cm"}}"#,
            r#"[{"timestamp":"2026-12-09T15:30:00Z","value":152.0,"unit":"cm"},
                {"timestamp":"2026-12-09T15:45:00+00:00","value":153.0,"unit":"cm"}]"#,
            r#"{"km":424.733,"latitude":49.48,"longitude":8.45}"#,
        );
        let parsed: StationSummaryResponse = serde_json::from_str(&json).unwrap();
        let m = StationMetrics::from_summary(&parsed, 1_755_000_600_000);
        assert_eq!(m.station_id, "rhein-mannheim");
        assert_eq!(m.current_level, 220.0);
        assert_eq!(
            m.measured_at_ms,
            parse_timestamp_ms("2026-12-19T15:00:00Z").unwrap()
        );
        assert_eq!(m.change_1day, -5.75);
        assert_eq!(m.change_3day, -40.5);
        assert_eq!(m.change_7day, -75.6);
        assert_eq!(m.unit, "cm");
        assert_eq!(m.history.len(), 2);
        assert!(m.history[0].timestamp_ms < m.history[1].timestamp_ms);
        assert_eq!(m.km, 424.733);
    }

    #[test]
    fn maps_empty_summary_and_null_location() {
        let json = summary_json(
            "null",
            "{}",
            "[]",
            r#"{"km":null,"latitude":null,"longitude":null}"#,
        );
        let parsed: StationSummaryResponse = serde_json::from_str(&json).unwrap();
        let m = StationMetrics::from_summary(&parsed, 42);
        assert!(m.current_level.is_nan());
        assert_eq!(m.measured_at_ms, 0);
        assert!(m.change_1day.is_nan());
        assert!(m.change_3day.is_nan());
        assert!(m.change_7day.is_nan());
        assert!(m.km.is_nan());
        assert!(m.latitude.is_nan());
        assert!(m.longitude.is_nan());
        assert!(m.history.is_empty());
        assert_eq!(m.fetched_at_ms, 42);
    }

    #[test]
    fn station_summary_maps_external_ids_and_null_location() {
        let json = r#"{"id":"x","name":"X","water":"Y",
            "location":{"km":null,"latitude":1.0,"longitude":null},
            "external_ids":[{"name":"pegelonline","id":"u"}]}"#;
        let station: Station = serde_json::from_str(json).unwrap();
        let s = StationSummary::from(&station);
        assert_eq!(s.external_ids.len(), 1);
        assert!(s.km.is_nan());
        assert_eq!(s.latitude, 1.0);
        assert!(s.longitude.is_nan());
    }
}
