//! Serde models mirroring the JSON shapes served by the wasserspiegel API
//! (`/api/v1`), verified against live responses.

use serde::{Deserialize, Deserializer, Serialize};

pub(crate) fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

pub(crate) fn deserialize_lenient_optional_string<'de, D>(
    deserializer: D,
) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match value {
        Some(serde_json::Value::String(s)) => Some(s),
        _ => None,
    })
}

fn deserialize_optional_state<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    deserialize_lenient_optional_string(deserializer)
}

fn deserialize_lenient_navigation_state<'de, D>(
    deserializer: D,
) -> Result<Option<NavigationStateRaw>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value.and_then(|v| serde_json::from_value::<NavigationStateRaw>(v).ok()))
}

fn deserialize_lenient_characteristics<'de, D>(
    deserializer: D,
) -> Result<Option<Vec<StationCharacteristicRaw>>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(match value {
        Some(serde_json::Value::Array(items)) => Some(
            items
                .into_iter()
                .filter_map(|item| serde_json::from_value(item).ok())
                .collect(),
        ),
        _ => None,
    })
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Location {
    #[serde(default)]
    pub km: Option<f64>,
    #[serde(default)]
    pub latitude: Option<f64>,
    #[serde(default)]
    pub longitude: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalId {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Station {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub water: String,
    #[serde(default)]
    pub location: Location,
    #[serde(default)]
    pub external_ids: Vec<ExternalId>,
    /// Main-flow navigation links present on summary/detail station objects.
    /// Kept lenient so older servers and malformed values degrade to absent.
    #[serde(default, deserialize_with = "deserialize_lenient_optional_string")]
    pub upstream_same_water_station_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_lenient_optional_string")]
    pub downstream_same_water_station_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Pagination {
    #[serde(default)]
    pub limit: i64,
    #[serde(default)]
    pub offset: i64,
    #[serde(default)]
    pub total: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StationListResponse {
    #[serde(default)]
    pub stations: Vec<Station>,
    #[serde(default)]
    pub pagination: Pagination,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ObservationItem {
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub value: f64,
    #[serde(default)]
    pub unit: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Trend {
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub value: f64,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub start_at: String,
    #[serde(default)]
    pub end_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Trends {
    #[serde(default)]
    pub p1d: Option<Trend>,
    #[serde(default)]
    pub p3d: Option<Trend>,
    #[serde(default)]
    pub p7d: Option<Trend>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WaterLevelSummary {
    #[serde(default)]
    pub station_id: String,
    #[serde(default)]
    pub period: String,
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub end: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default, deserialize_with = "deserialize_lenient_optional_string")]
    pub datum: Option<String>,
    #[serde(default)]
    pub latest: Option<ObservationItem>,
    #[serde(default)]
    pub trend: Trends,
    #[serde(default)]
    pub observations: Vec<ObservationItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StationCharacteristicRaw {
    #[serde(default, deserialize_with = "null_as_default")]
    pub shortname: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub longname: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub unit: String,
    #[serde(default)]
    pub value: Option<f64>,
    #[serde(default)]
    pub occurrences: Option<Vec<String>>,
    #[serde(default)]
    pub timespan_start: Option<String>,
    #[serde(default)]
    pub timespan_end: Option<String>,
    #[serde(default)]
    pub valid_from: Option<String>,
}

/// Finite characteristic entry exposed to the app. Invalid raw entries
/// (empty shortname, missing/null/non-finite value) never reach this type.
#[derive(Debug, Clone, PartialEq)]
pub struct StationCharacteristic {
    pub shortname: String,
    pub longname: String,
    pub unit: String,
    pub value: f64,
    pub occurrences: Vec<String>,
    pub timespan_start: Option<String>,
    pub timespan_end: Option<String>,
    pub valid_from: Option<String>,
}

impl From<&StationCharacteristic> for StationCharacteristicRaw {
    fn from(c: &StationCharacteristic) -> Self {
        StationCharacteristicRaw {
            shortname: c.shortname.clone(),
            longname: c.longname.clone(),
            unit: c.unit.clone(),
            value: Some(c.value).filter(|v| v.is_finite()),
            occurrences: Some(c.occurrences.clone()),
            timespan_start: c.timespan_start.clone(),
            timespan_end: c.timespan_end.clone(),
            valid_from: c.valid_from.clone(),
        }
    }
}

impl StationCharacteristicRaw {
    pub fn into_domain(self) -> Option<StationCharacteristic> {
        if self.shortname.trim().is_empty() {
            return None;
        }
        let value = self.value.filter(|v| v.is_finite())?;
        Some(StationCharacteristic {
            shortname: self.shortname,
            longname: self.longname,
            unit: self.unit,
            value,
            occurrences: self.occurrences.unwrap_or_default(),
            timespan_start: self.timespan_start,
            timespan_end: self.timespan_end,
            valid_from: self.valid_from,
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NavigationStateRaw {
    #[serde(default, deserialize_with = "deserialize_optional_state")]
    pub state_mnw_mhw: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_state")]
    pub state_nsw_hsw: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationState {
    pub state_mnw_mhw: String,
    pub state_nsw_hsw: String,
}

impl Default for NavigationState {
    fn default() -> Self {
        NavigationState {
            state_mnw_mhw: "unknown".to_string(),
            state_nsw_hsw: "unknown".to_string(),
        }
    }
}

pub fn normalize_navigation_state(raw: Option<&str>) -> String {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("low") => "low",
        Some("normal") => "normal",
        Some("high") => "high",
        _ => "unknown",
    }
    .to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StationSummaryResponse {
    #[serde(default)]
    pub station: Station,
    #[serde(default, deserialize_with = "deserialize_lenient_characteristics")]
    pub characteristic_values: Option<Vec<StationCharacteristicRaw>>,
    #[serde(default, deserialize_with = "deserialize_lenient_navigation_state")]
    pub navigation_state: Option<NavigationStateRaw>,
    #[serde(default)]
    pub water_level: Option<WaterLevelSummary>,
}

impl StationSummaryResponse {
    /// Validate the minimum summary shape before publishing/caching.
    /// Sparse optional fields (latest null, empty trends/observations,
    /// optional characteristics/navigation/location) remain valid.
    pub fn validate_for(&self, requested_id: &str) -> crate::error::CoreResult<()> {
        let requested = requested_id.trim();
        let station_id = self.station.id.as_str();
        if station_id.is_empty()
            || station_id.trim() != station_id
            || !station_id.eq_ignore_ascii_case(requested)
        {
            return Err(crate::error::CoreError::Parse(
                "summary station id is missing or mismatched".into(),
            ));
        }
        let water_level = self
            .water_level
            .as_ref()
            .ok_or_else(|| crate::error::CoreError::Parse("summary missing water_level".into()))?;
        let water_level_id = water_level.station_id.as_str();
        if water_level_id.is_empty()
            || water_level_id.trim() != water_level_id
            || !water_level_id.eq_ignore_ascii_case(requested)
        {
            return Err(crate::error::CoreError::Parse(
                "summary water_level station id is missing or mismatched".into(),
            ));
        }
        if water_level.unit.trim().is_empty() {
            return Err(crate::error::CoreError::Parse(
                "summary water_level unit is missing".into(),
            ));
        }
        Ok(())
    }

    pub fn domain_characteristics(&self) -> Vec<StationCharacteristic> {
        self.characteristic_values
            .as_deref()
            .unwrap_or_default()
            .iter()
            .cloned()
            .filter_map(StationCharacteristicRaw::into_domain)
            .collect()
    }

    pub fn domain_navigation_state(&self) -> NavigationState {
        match self.navigation_state.as_ref() {
            Some(raw) => NavigationState {
                state_mnw_mhw: normalize_navigation_state(raw.state_mnw_mhw.as_deref()),
                state_nsw_hsw: normalize_navigation_state(raw.state_nsw_hsw.as_deref()),
            },
            None => NavigationState::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MapTrends {
    #[serde(default)]
    pub p1d: Option<f64>,
    #[serde(default)]
    pub p3d: Option<f64>,
    #[serde(default)]
    pub p7d: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MapStats {
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub end: String,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub observation_count: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MapOverviewStation {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub water: String,
    #[serde(default)]
    pub location: Location,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_collectable: bool,
    #[serde(default)]
    pub datum: Option<String>,
    #[serde(default)]
    pub is_stale: bool,
    #[serde(default)]
    pub latest: Option<ObservationItem>,
    #[serde(default)]
    pub trend: MapTrends,
    #[serde(default)]
    pub stats: Option<MapStats>,
    #[serde(default)]
    pub trend_status: String,
    #[serde(default)]
    pub level_status: String,
    #[serde(default)]
    pub range_status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MapOverviewResponse {
    pub generated_at: String,
    pub period: String,
    pub unit: String,
    pub stations: Vec<MapOverviewStation>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WaterOverviewResponse {
    pub water: String,
    pub generated_at: String,
    pub period: String,
    pub unit: String,
    pub stations: Vec<MapOverviewStation>,
}

/// Error envelope: `{"error": "..."}`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiError {
    #[serde(default)]
    pub error: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_v1_station_list_and_nulls() {
        let json = r#"{
            "stations": [
                {
                    "id": "rhein-mannheim",
                    "name": "MANNHEIM",
                    "water": "RHEIN",
                    "location": {"km": 424.733, "latitude": 49.48, "longitude": 8.45},
                    "external_ids": [{"name": "pegelonline", "id": "uuid-1"}]
                },
                {
                    "id": "river-unknown",
                    "name": "UNKNOWN",
                    "water": "RIVER",
                    "location": {"km": null, "latitude": null, "longitude": null},
                    "external_ids": []
                }
            ],
            "pagination": {"limit": 50, "offset": 0, "total": 2}
        }"#;
        let list: StationListResponse = serde_json::from_str(json).unwrap();
        assert_eq!(list.stations.len(), 2);
        assert_eq!(list.stations[0].external_ids[0].id, "uuid-1");
        assert_eq!(list.stations[1].location.km, None);
        assert_eq!(list.pagination.total, 2);
    }

    #[test]
    fn deserializes_v1_summary_with_missing_parts() {
        let json = r#"{
            "station": {"id": "x", "name": "X", "water": "Y",
                        "location": {"km": null, "latitude": null, "longitude": null},
                        "external_ids": []},
            "water_level": {
                "station_id": "x",
                "period": "P10D",
                "start": "2026-12-09T00:00:00Z",
                "end": "2026-12-19T00:00:00Z",
                "unit": "cm",
                "latest": null,
                "trend": {},
                "observations": []
            }
        }"#;
        let summary: StationSummaryResponse = serde_json::from_str(json).unwrap();
        let water_level = summary.water_level.as_ref().unwrap();
        assert!(water_level.latest.is_none());
        assert!(water_level.trend.p1d.is_none());
        assert!(water_level.observations.is_empty());
    }

    #[test]
    fn summary_validation_rejects_partial_or_mismatched_payloads() {
        let valid = serde_json::json!({
            "station": {"id": "rhein-mannheim", "name": "MANNHEIM", "water": "RHEIN"},
            "water_level": {"station_id": "RHEIN-MANNHEIM", "unit": "cm",
                "latest": null, "trend": {}, "observations": []}
        });
        let summary: StationSummaryResponse = serde_json::from_value(valid).unwrap();
        assert!(summary.validate_for("rhein-mannheim").is_ok());

        let missing_water = serde_json::json!({
            "station": {"id": "rhein-mannheim", "name": "MANNHEIM", "water": "RHEIN"}
        });
        let summary: StationSummaryResponse = serde_json::from_value(missing_water).unwrap();
        assert!(summary.validate_for("rhein-mannheim").is_err());

        let mismatched_station = serde_json::json!({
            "station": {"id": "rhein-worms", "name": "WORMS", "water": "RHEIN"},
            "water_level": {"station_id": "rhein-mannheim", "unit": "cm",
                "latest": null, "trend": {}, "observations": []}
        });
        let summary: StationSummaryResponse = serde_json::from_value(mismatched_station).unwrap();
        assert!(summary.validate_for("rhein-mannheim").is_err());

        let mismatched_water = serde_json::json!({
            "station": {"id": "rhein-mannheim", "name": "MANNHEIM", "water": "RHEIN"},
            "water_level": {"station_id": "rhein-worms", "unit": "cm",
                "latest": null, "trend": {}, "observations": []}
        });
        let summary: StationSummaryResponse = serde_json::from_value(mismatched_water).unwrap();
        assert!(summary.validate_for("rhein-mannheim").is_err());

        let empty_unit = serde_json::json!({
            "station": {"id": "rhein-mannheim", "name": "MANNHEIM", "water": "RHEIN"},
            "water_level": {"station_id": "rhein-mannheim", "unit": " ",
                "latest": null, "trend": {}, "observations": []}
        });
        let summary: StationSummaryResponse = serde_json::from_value(empty_unit).unwrap();
        assert!(summary.validate_for("rhein-mannheim").is_err());

        let padded_station = serde_json::json!({
            "station": {"id": " rhein-mannheim ", "name": "MANNHEIM", "water": "RHEIN"},
            "water_level": {"station_id": "rhein-mannheim", "unit": "cm",
                "latest": null, "trend": {}, "observations": []}
        });
        let summary: StationSummaryResponse = serde_json::from_value(padded_station).unwrap();
        assert!(summary.validate_for("rhein-mannheim").is_err());

        let padded_water = serde_json::json!({
            "station": {"id": "rhein-mannheim", "name": "MANNHEIM", "water": "RHEIN"},
            "water_level": {"station_id": " rhein-mannheim ", "unit": "cm",
                "latest": null, "trend": {}, "observations": []}
        });
        let summary: StationSummaryResponse = serde_json::from_value(padded_water).unwrap();
        assert!(summary.validate_for("rhein-mannheim").is_err());
    }

    #[test]
    fn trend_bounds_are_optional() {
        let json = r#"{"timestamp":"2026-12-19T15:00:00Z","value":-1.5,"unit":"cm"}"#;
        let trend: Trend = serde_json::from_str(json).unwrap();
        assert_eq!(trend.value, -1.5);
        assert!(trend.start_at.is_empty());
    }

    fn summary_with(characteristics: &str, navigation: &str) -> String {
        format!(
            r#"{{
                "station": {{"id":"x","name":"X","water":"Y","location":{{}},"external_ids":[]}},
                "characteristic_values": {characteristics},
                "navigation_state": {navigation},
                "water_level": {{"station_id":"x","unit":"cm","latest":null,"trend":{{}},"observations":[]}}
            }}"#
        )
    }

    #[test]
    fn maps_characteristics_dropping_only_invalid_entries() {
        let json = summary_with(
            r#"[
                {"shortname":"MNW","longname":"Mittel der Niedrigwasserstände","unit":"cm","value":132.0,
                 "timespan_start":"2010-11-01","timespan_end":"2020-10-31"},
                {"shortname":"  ","longname":"bad","unit":"cm","value":1.0},
                {"shortname":"NOVALUE","longname":"bad","unit":"cm"},
                {"shortname":"NULLVALUE","longname":"bad","unit":"cm","value":null},
                {"shortname":"EMPTYLONG","longname":"","unit":"cm","value":0.0,
                 "occurrences":["1950-01-01","2020-02-02"],"valid_from":"2004-01-01"},
                {"shortname":"UNKNOWN","longname":"Custom","unit":"cm","value":-5.5}
            ]"#,
            r#"{"state_mnw_mhw":"normal","state_nsw_hsw":"high"}"#,
        );
        let parsed: StationSummaryResponse = serde_json::from_str(&json).unwrap();
        let values = parsed.domain_characteristics();
        assert_eq!(values.len(), 3);
        assert_eq!(values[0].shortname, "MNW");
        assert_eq!(values[0].timespan_start.as_deref(), Some("2010-11-01"));
        assert_eq!(values[0].occurrences.len(), 0);
        assert_eq!(values[1].shortname, "EMPTYLONG");
        assert_eq!(values[1].longname, "");
        assert_eq!(values[1].value, 0.0);
        assert_eq!(values[1].occurrences, vec!["1950-01-01", "2020-02-02"]);
        assert_eq!(values[1].valid_from.as_deref(), Some("2004-01-01"));
        assert_eq!(values[2].shortname, "UNKNOWN");
        assert_eq!(values[2].value, -5.5);
        assert_eq!(values[2].longname, "Custom");
    }

    #[test]
    fn drops_non_finite_characteristics() {
        let raw = vec![
            StationCharacteristicRaw {
                shortname: "NAN".into(),
                value: Some(f64::NAN),
                ..Default::default()
            },
            StationCharacteristicRaw {
                shortname: "INF".into(),
                value: Some(f64::INFINITY),
                ..Default::default()
            },
            StationCharacteristicRaw {
                shortname: "OK".into(),
                value: Some(12.5),
                ..Default::default()
            },
        ];
        let mapped: Vec<StationCharacteristic> = raw
            .into_iter()
            .filter_map(StationCharacteristicRaw::into_domain)
            .collect();
        assert_eq!(mapped.len(), 1);
        assert_eq!(mapped[0].shortname, "OK");
    }

    #[test]
    fn missing_null_and_non_array_characteristics_are_empty() {
        for raw in ["null", "[]"] {
            let parsed: StationSummaryResponse =
                serde_json::from_str(&summary_with(raw, "null")).unwrap();
            assert!(parsed.domain_characteristics().is_empty());
        }
        // Missing field entirely.
        let json = r#"{
            "station": {"id":"x","name":"X","water":"Y","location":{},"external_ids":[]},
            "water_level": {"station_id":"x","unit":"cm","latest":null,"trend":{},"observations":[]}
        }"#;
        let parsed: StationSummaryResponse = serde_json::from_str(json).unwrap();
        assert!(parsed.domain_characteristics().is_empty());

        // Non-array/non-object shapes degrade instead of failing the summary.
        let parsed: StationSummaryResponse =
            serde_json::from_str(&summary_with(r#"{"bad":1}"#, r#"["bad"]"#)).unwrap();
        assert!(parsed.domain_characteristics().is_empty());
        assert_eq!(parsed.domain_navigation_state(), NavigationState::default());
    }

    #[test]
    fn navigation_state_passthrough_and_normalization() {
        let cases = [
            ("low", "normal", "low", "normal"),
            ("normal", "high", "normal", "high"),
            ("unknown", "unknown", "unknown", "unknown"),
            ("LOW", "High", "low", "high"),
            ("bogus", "", "unknown", "unknown"),
        ];
        for (a, b, expected_a, expected_b) in cases {
            let json = summary_with(
                "[]",
                &format!(r#"{{"state_mnw_mhw":"{a}","state_nsw_hsw":"{b}"}}"#),
            );
            let parsed: StationSummaryResponse = serde_json::from_str(&json).unwrap();
            let state = parsed.domain_navigation_state();
            assert_eq!(state.state_mnw_mhw, expected_a, "{a}");
            assert_eq!(state.state_nsw_hsw, expected_b, "{b}");
        }

        // One unrecognized/missing field only affects that state.
        for nav in [
            r#"{"state_mnw_mhw":"low"}"#,
            r#"{"state_mnw_mhw":"low","state_nsw_hsw":null}"#,
            r#"{"state_mnw_mhw":"low","state_nsw_hsw":7}"#,
        ] {
            let parsed: StationSummaryResponse =
                serde_json::from_str(&summary_with("[]", nav)).unwrap();
            let state = parsed.domain_navigation_state();
            assert_eq!(state.state_mnw_mhw, "low");
            assert_eq!(state.state_nsw_hsw, "unknown");
        }
        for nav in ["null", r#""string""#, "[]", "42"] {
            let parsed: StationSummaryResponse =
                serde_json::from_str(&summary_with("[]", nav)).unwrap();
            assert_eq!(parsed.domain_navigation_state(), NavigationState::default());
        }
    }

    #[test]
    fn server_navigation_state_is_not_recomputed_locally() {
        // Latest 220 lies between thresholds, which would be normal locally,
        // but the server says low and that must be preserved.
        let json = r#"{
            "station": {"id":"x","name":"X","water":"Y","location":{},"external_ids":[]},
            "characteristic_values": [
                {"shortname":"MNW","longname":"MNW","unit":"cm","value":100.0},
                {"shortname":"MHW","longname":"MHW","unit":"cm","value":200.0}
            ],
            "navigation_state": {"state_mnw_mhw":"low","state_nsw_hsw":"normal"},
            "water_level": {
                "station_id":"x","unit":"cm",
                "latest":{"timestamp":"2026-12-19T15:00:00Z","value":220.0,"unit":"cm"},
                "trend":{},"observations":[]
            }
        }"#;
        let parsed: StationSummaryResponse = serde_json::from_str(json).unwrap();
        let state = parsed.domain_navigation_state();
        assert_eq!(state.state_mnw_mhw, "low");
        assert_eq!(state.state_nsw_hsw, "normal");
    }
}
