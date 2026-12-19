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
    assert_eq!(metrics.station_name, "MANNHEIM");
    assert!(metrics.current_level.is_finite());
    assert!(metrics.measured_at_ms > 0);
    assert!(metrics.history.len() > 100);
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
