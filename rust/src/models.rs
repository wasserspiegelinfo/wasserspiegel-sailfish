//! Serde models mirroring the JSON shapes served by the wasserspiegel API
//! (`/api/v1`), verified against live responses.

use serde::{Deserialize, Serialize};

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
    #[serde(default)]
    pub latest: Option<ObservationItem>,
    #[serde(default)]
    pub trend: Trends,
    #[serde(default)]
    pub observations: Vec<ObservationItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StationSummaryResponse {
    #[serde(default)]
    pub station: Station,
    #[serde(default)]
    pub water_level: WaterLevelSummary,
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
        assert!(summary.water_level.latest.is_none());
        assert!(summary.water_level.trend.p1d.is_none());
        assert!(summary.water_level.observations.is_empty());
    }

    #[test]
    fn trend_bounds_are_optional() {
        let json = r#"{"timestamp":"2026-12-19T15:00:00Z","value":-1.5,"unit":"cm"}"#;
        let trend: Trend = serde_json::from_str(json).unwrap();
        assert_eq!(trend.value, -1.5);
        assert!(trend.start_at.is_empty());
    }
}
