//! Integration tests against JSON fixtures for the wasserspiegel `/api/v1`
//! API shapes.

use std::fs;
use std::path::PathBuf;

use wasserspiegel_core::client::Client;
use wasserspiegel_core::domain::{parse_timestamp_ms, MapOverview, StationMetrics, StationSummary};
use wasserspiegel_core::error::CoreError;
use wasserspiegel_core::models::{
    ApiError, MapOverviewResponse, StationListResponse, StationSummaryResponse,
};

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
fn parses_full_mannheim_characteristics_and_navigation_state() {
    let summary: StationSummaryResponse =
        serde_json::from_str(&fixture("station_summary_characteristics_v1.json")).unwrap();
    let raw = summary.characteristic_values.as_ref().unwrap();
    assert_eq!(raw.len(), 12);

    let values = summary.domain_characteristics();
    let names: Vec<&str> = values.iter().map(|c| c.shortname.as_str()).collect();
    assert_eq!(
        names,
        vec!["GlW", "HHW", "HSW", "HW", "MHW", "MNW", "MW", "M_I", "M_II", "NNW", "NW", "TuGLW"]
    );

    let glw = &values[0];
    assert_eq!(glw.longname, "gleichwertiger Wasserstand");
    assert_eq!(glw.unit, "cm");
    assert_eq!(glw.value, 155.0);
    assert_eq!(glw.valid_from.as_deref(), Some("2023-01-01"));
    assert!(glw.occurrences.is_empty());

    let hhw = &values[1];
    assert_eq!(hhw.value, 917.0);
    assert_eq!(hhw.occurrences, vec!["1882-12-29"]);

    let hw = &values[3];
    assert_eq!(hw.occurrences, vec!["2013-06-03"]);
    assert_eq!(hw.timespan_start.as_deref(), Some("2010-11-01"));
    assert_eq!(hw.timespan_end.as_deref(), Some("2020-10-31"));

    let mnw = &values[5];
    assert_eq!(mnw.value, 132.0);
    assert_eq!(mnw.timespan_start.as_deref(), Some("2010-11-01"));
    assert_eq!(mnw.timespan_end.as_deref(), Some("2020-10-31"));

    let tuglw = values.last().unwrap();
    assert_eq!(tuglw.shortname, "TuGLW");
    assert_eq!(tuglw.value, 210.0);

    let nav = summary.domain_navigation_state();
    assert_eq!(nav.state_mnw_mhw, "normal");
    assert_eq!(nav.state_nsw_hsw, "normal");

    // Existing summary mapping still works alongside the new fields.
    let metrics = StationMetrics::from_summary(&summary, 1_755_000_600_000).unwrap();
    assert_eq!(metrics.current_level, 198.0);
    assert_eq!(metrics.unit, "cm");
    assert_eq!(metrics.history.len(), 3);
    assert_eq!(metrics.characteristics.len(), 12);
    assert_eq!(metrics.characteristics[0].shortname, "GlW");
    assert_eq!(metrics.navigation_state.state_mnw_mhw, "normal");
    assert_eq!(metrics.navigation_state.state_nsw_hsw, "normal");
}

#[test]
fn parses_station_summary_into_metrics() {
    let summary: StationSummaryResponse =
        serde_json::from_str(&fixture("station_summary_v1.json")).unwrap();
    let metrics = StationMetrics::from_summary(&summary, 1_755_000_600_000).unwrap();

    assert_eq!(metrics.station_id, "rhein-mannheim");
    assert_eq!(metrics.station_name, "MANNHEIM");
    assert_eq!(metrics.water, "RHEIN");
    assert_eq!(metrics.unit, "cm");
    assert_eq!(metrics.datum, "");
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
fn parses_summary_datum_variants() {
    let normalnull: StationSummaryResponse =
        serde_json::from_str(&fixture("station_summary_normalnull_v1.json")).unwrap();
    let metrics = StationMetrics::from_summary(&normalnull, 0).unwrap();
    assert_eq!(metrics.datum, "normalnull");

    let with_datum = |datum: &str| {
        format!(
            r#"{{"station":{{"id":"x","name":"X","water":"Y"}},
                "water_level":{{"station_id":"x","unit":"cm",{datum}
                    "latest":null,"trend":{{}},"observations":[]}}}}"#
        )
    };
    for (raw, expected) in [
        (r#""datum":"gauge","#, "gauge"),
        (r#""datum":null,"#, ""),
        (r#""datum":"unknown-value","#, ""),
        ("", ""),
    ] {
        let summary: StationSummaryResponse = serde_json::from_str(&with_datum(raw)).unwrap();
        let metrics = StationMetrics::from_summary(&summary, 0).unwrap();
        assert_eq!(metrics.datum, expected, "datum case {raw}");
    }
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
    let metrics = StationMetrics::from_summary(&summary, 0).unwrap();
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
    assert!(StationMetrics::from_summary(&summary, 0)
        .unwrap()
        .history
        .is_empty());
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
    let metrics = StationMetrics::from_summary(&summary, 0).unwrap();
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

#[test]
fn parses_map_overview_fixture_with_missing_fields_and_unknown_status() {
    let response: MapOverviewResponse =
        serde_json::from_str(&fixture("map_overview_v1.json")).unwrap();
    let overview = MapOverview::from_response(&response, 1_755_000_600_000).unwrap();
    assert_eq!(
        overview.generated_at_ms,
        parse_timestamp_ms("2026-12-25T08:30:17Z").unwrap()
    );
    assert_eq!(overview.fetched_at_ms, 1_755_000_600_000);
    assert_eq!(overview.period, "P90D");
    assert_eq!(overview.unit, "cm");
    assert_eq!(overview.stations.len(), 4);

    let mannheim = &overview.stations[0];
    assert_eq!(mannheim.name, "MANNHEIM");
    assert_eq!(mannheim.datum, "gauge");
    assert!(mannheim.has_latest);
    assert_eq!(mannheim.latest_value, 211.0);
    assert_eq!(mannheim.change_1day, 6.5);
    assert_eq!(mannheim.stats_observation_count, 100);
    assert_eq!(mannheim.marker_state, "rising");
    assert_eq!(mannheim.range_status, "near_high");

    let nn = &overview.stations[1];
    assert_eq!(nn.datum, "normalnull");
    assert!(nn.km.is_nan());
    assert!(nn.change_3day.is_nan());
    assert_eq!(nn.change_7day, 1.0);
    assert!(!nn.has_stats);
    assert_eq!(nn.marker_state, "falling");

    let no_datum = &overview.stations[2];
    assert_eq!(no_datum.datum, "");
    assert!(!no_datum.has_latest);
    assert!(no_datum.latest_value.is_nan());
    assert!(no_datum.latitude.is_nan());
    assert_eq!(no_datum.trend_status, "unknown");
    assert_eq!(no_datum.level_status, "unknown");
    assert_eq!(no_datum.range_status, "unknown");
    assert_eq!(no_datum.marker_state, "unknown");

    let null_datum = &overview.stations[3];
    assert_eq!(null_datum.datum, "");
    assert_eq!(null_datum.stats_observation_count, 0);
    assert_eq!(null_datum.latest_value, 120.0);
    assert_eq!(null_datum.marker_state, "stable");
}

#[test]
fn map_overview_envelope_requires_required_fields() {
    let missing_stations = r#"{"generated_at":"2026-12-25T08:30:17Z","period":"P90D","unit":"cm"}"#;
    assert!(serde_json::from_str::<MapOverviewResponse>(missing_stations).is_err());
    let malformed = r#"{"generated_at":"2026-12-25T08:30:17Z","period":"P90D","unit":"cm","stations":[{"id":"x"}]}"#;
    let response: MapOverviewResponse = serde_json::from_str(malformed).unwrap();
    let overview = MapOverview::from_response(&response, 1).unwrap();
    assert_eq!(overview.stations.len(), 1);
    assert_eq!(overview.stations[0].marker_state, "unknown");
}
