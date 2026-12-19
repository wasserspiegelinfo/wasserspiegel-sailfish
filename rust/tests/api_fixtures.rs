//! Integration tests against JSON fixtures for the wasserspiegel `/api/v1`
//! API shapes.

use std::fs;
use std::path::PathBuf;

use wasserspiegel_core::client::Client;
use wasserspiegel_core::domain::{parse_timestamp_ms, StationMetrics, StationSummary};
use wasserspiegel_core::error::CoreError;
use wasserspiegel_core::models::{ApiError, StationListResponse, StationSummaryResponse};

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    fs::read_to_string(path).unwrap()
}

#[test]
fn parses_station_list_v1() {
    let list: StationListResponse = serde_json::from_str(&fixture("stations_v1.json")).unwrap();
    assert_eq!(list.stations.len(), 3);
    assert_eq!(list.pagination.total, 788);

    let mannheim = list
        .stations
        .iter()
        .find(|s| s.id == "rhein-mannheim")
        .expect("rhein-mannheim in fixture");
    assert_eq!(mannheim.name, "MANNHEIM");
    assert_eq!(mannheim.water, "RHEIN");
    assert_eq!(mannheim.external_ids[0].name, "pegelonline");
    assert_eq!(
        mannheim.external_ids[0].id,
        "57090802-c51a-4d09-8340-b4453cd0e1f5"
    );

    let summaries: Vec<StationSummary> = list.stations.iter().map(Into::into).collect();
    assert_eq!(summaries.len(), list.stations.len());
    assert!(summaries.iter().all(|s| !s.id.is_empty()));
    let missing = summaries
        .iter()
        .find(|s| s.id == "spree-berlin-plotzensee-op")
        .expect("missing-location station");
    assert!(missing.km.is_nan());
    assert!(missing.latitude.is_nan());
    assert!(missing.longitude.is_nan());
    assert_eq!(missing.external_ids.len(), 1);
}

#[test]
fn parses_station_summary_into_metrics() {
    let summary: StationSummaryResponse =
        serde_json::from_str(&fixture("station_summary_v1.json")).unwrap();
    let metrics = StationMetrics::from_summary(&summary, 1_755_000_600_000);

    assert_eq!(metrics.station_id, "rhein-mannheim");
    assert_eq!(metrics.station_name, "MANNHEIM");
    assert_eq!(metrics.water, "RHEIN");
    assert_eq!(metrics.unit, "cm");
    assert_eq!(metrics.current_level, 220.0);
    assert_eq!(
        metrics.measured_at_ms,
        parse_timestamp_ms("2026-12-19T15:00:00Z").unwrap()
    );
    assert_eq!(metrics.change_1day, -5.75);
    assert!((metrics.change_3day - (-40.479166666666686)).abs() < 1e-9);
    assert!((metrics.change_7day - (-75.625)).abs() < 1e-9);

    assert_eq!(metrics.history.len(), 2);
    assert!(metrics
        .history
        .windows(2)
        .all(|w| w[0].timestamp_ms <= w[1].timestamp_ms));
    assert_eq!(metrics.km, 424.733);
    assert_eq!(metrics.fetched_at_ms, 1_755_000_600_000);
}

#[test]
fn tolerates_missing_latest_trends_and_observations() {
    let json = r#"{
        "station": {"id": "spree-berlin-plotzensee-op", "name": "BERLIN-PLÖTZENSEE OP",
                    "water": "SPREE",
                    "location": {"km": null, "latitude": null, "longitude": null},
                    "external_ids": []},
        "water_level": {
            "station_id": "spree-berlin-plotzensee-op",
            "period": "P10D",
            "unit": "cm",
            "latest": null,
            "trend": {},
            "observations": []
        }
    }"#;
    let summary: StationSummaryResponse = serde_json::from_str(json).unwrap();
    let metrics = StationMetrics::from_summary(&summary, 0);
    assert!(metrics.current_level.is_nan());
    assert_eq!(metrics.measured_at_ms, 0);
    assert!(metrics.change_1day.is_nan());
    assert!(metrics.change_3day.is_nan());
    assert!(metrics.change_7day.is_nan());
    assert!(metrics.km.is_nan());
    assert!(metrics.latitude.is_nan());
    assert!(metrics.longitude.is_nan());
    assert!(metrics.history.is_empty());
    assert_eq!(metrics.unit, "cm");

    // A payload missing the observations field entirely yields empty history.
    let without_observations = r#"{
        "station": {"id": "x", "name": "X", "water": "Y", "location": {}, "external_ids": []},
        "water_level": {"station_id": "x", "unit": "cm", "latest": null, "trend": {}}
    }"#;
    let summary: StationSummaryResponse = serde_json::from_str(without_observations).unwrap();
    assert!(StationMetrics::from_summary(&summary, 0).history.is_empty());
}

#[test]
fn trend_bounds_are_lenient() {
    let json = r#"{
        "station": {"id": "x", "name": "X", "water": "Y", "location": {}, "external_ids": []},
        "water_level": {
            "station_id": "x", "unit": "cm", "latest": null,
            "trend": {"p1d": {"timestamp": "2026-12-19T15:00:00Z", "value": -1.5, "unit": "cm"}},
            "observations": []
        }
    }"#;
    let summary: StationSummaryResponse = serde_json::from_str(json).unwrap();
    let metrics = StationMetrics::from_summary(&summary, 0);
    assert_eq!(metrics.change_1day, -1.5);
    assert!(metrics.change_3day.is_nan());
}

#[test]
fn parses_error_envelopes() {
    let station_err: ApiError = serde_json::from_str(&fixture("error_notfound_v1.json")).unwrap();
    assert!(station_err.error.contains("station not found"));
    let route_err: ApiError =
        serde_json::from_str(&fixture("error_route_not_found_v1.json")).unwrap();
    assert_eq!(route_err.error, "route not found");
}

#[test]
fn client_rejects_bad_base_urls_and_normalizes_v1() {
    assert!(matches!(
        Client::new("not-a-url"),
        Err(CoreError::Config(_))
    ));
    let client = Client::new(" https://x.example/api/v1/ ").unwrap();
    assert_eq!(client.api_base(), "https://x.example");
}
