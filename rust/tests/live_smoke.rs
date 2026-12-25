//! Live API smoke test. Ignored by default; run with:
//!   cargo test --test live_smoke -- --ignored --nocapture
//! Uses WASSERSPIEGEL_API (defaults to https://api.wasserspiegel.info).
//! Public read endpoints require no token.

use wasserspiegel_core::client::Client;
use wasserspiegel_core::error::CoreError;

fn api_base() -> String {
    std::env::var("WASSERSPIEGEL_API")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "https://api.wasserspiegel.info".to_string())
}

#[test]
#[ignore]
fn fetch_real_station_without_token() {
    let client = Client::new(api_base()).unwrap();

    let count = client.fetch_station_count().unwrap();
    println!("station count: {count}");
    assert!(count > 500);

    let stations = client.list_stations().unwrap();
    println!("stations: {}", stations.len());
    assert_eq!(stations.len() as i64, count);
    assert!(stations.len() > 500);

    let mannheim = stations
        .iter()
        .find(|s| s.name.contains("MANNHEIM") && s.water == "RHEIN")
        .expect("MANNHEIM/RHEIN present");
    assert!(!mannheim.id.contains('/'));
    assert!(!mannheim.external_ids.is_empty());

    let metrics = client.fetch_station(&mannheim.id).unwrap();
    println!(
        "{} / {}: {} {} (measured {}, trend 1d {})",
        metrics.station_name,
        metrics.water,
        metrics.current_level,
        metrics.unit,
        metrics.measured_at_ms,
        metrics.change_1day
    );
    println!(
        "characteristics: {} navigation: {}/{}",
        metrics.characteristics.len(),
        metrics.navigation_state.state_mnw_mhw,
        metrics.navigation_state.state_nsw_hsw
    );
    assert_eq!(metrics.station_name, "MANNHEIM");
    assert!(metrics.current_level.is_finite());
    assert!(metrics.measured_at_ms > 0);
    assert!(metrics.history.len() > 100);
    assert!(!metrics.characteristics.is_empty());
    assert!(metrics
        .characteristics
        .iter()
        .any(|c| c.shortname.eq_ignore_ascii_case("MNW")));
    assert!(metrics
        .characteristics
        .iter()
        .any(|c| c.shortname.eq_ignore_ascii_case("MHW")));
    assert!(metrics
        .characteristics
        .iter()
        .all(|c| c.value.is_finite() && !c.shortname.trim().is_empty()));
    for state in [
        &metrics.navigation_state.state_mnw_mhw,
        &metrics.navigation_state.state_nsw_hsw,
    ] {
        assert!(["low", "normal", "high", "unknown"].contains(&state.as_str()));
    }
}

#[test]
#[ignore]
fn fetch_real_map_overview_without_token() {
    let client = Client::new(api_base()).unwrap();
    let overview = client.fetch_map_overview().unwrap();
    println!(
        "overview: {} stations, generated {}, fetched {}, period {}, unit {}",
        overview.stations.len(),
        overview.generated_at_ms,
        overview.fetched_at_ms,
        overview.period,
        overview.unit
    );
    assert!(overview.stations.len() > 500);
    assert!(overview.generated_at_ms > 0);
    assert!(overview.fetched_at_ms > 0);
    assert_eq!(overview.period, "P90D");
    assert_eq!(overview.unit, "cm");
    assert!(overview.stations.iter().any(|s| s.marker_state == "rising"
        || s.marker_state == "falling"
        || s.marker_state == "stable"));
    assert!(overview
        .stations
        .iter()
        .any(|s| !s.has_latest || s.km.is_nan() || !s.has_stats));
    for s in &overview.stations {
        assert!(["rising", "falling", "stable", "unknown"].contains(&s.marker_state.as_str()));
        assert!(["near_low", "normal", "near_high", "unknown"].contains(&s.level_status.as_str()));
        assert!(["near_low", "normal", "near_high", "unknown"].contains(&s.range_status.as_str()));
    }
}

#[test]
#[ignore]
fn notfound_station_error_mapping() {
    let client = Client::new(api_base()).unwrap();
    let err = client.fetch_station("does-not-exist").unwrap_err();
    println!("error: {err}");
    assert!(matches!(err, CoreError::StationNotFound(_)));
}

#[test]
#[ignore]
fn route_not_found_is_config_error() {
    let base = format!("{}/wrong-base", api_base());
    let client = Client::new(base).unwrap();
    let err = client.fetch_station_count().unwrap_err();
    println!("error: {err}");
    assert!(matches!(err, CoreError::Config(_)));
}
