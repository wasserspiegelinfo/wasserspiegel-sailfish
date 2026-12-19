//! wasserspiegel-core: Rust core for the Sailfish OS Wasserspiegel app.
//!
//! All networking, parsing, caching and graph math lives here; the C++
//! layer is thin glue that calls into the cxx bridge from a worker
//! thread and forwards results to QML.

pub mod cache;
pub mod client;
pub mod domain;
pub mod error;
pub mod graph;
pub mod migration;
pub mod models;

use cache::Cache;
use client::Client;
use domain::{MeasurementPoint, StationMetrics, StationSummary};
use error::{CoreError, CoreResult};
use migration::{MigrationState, RecentStation};
use models::ExternalId;
use std::sync::{Arc, RwLock};

/// Bridge types and entry points exposed to C++ under namespace
/// `wasserspiegel`. All functions are blocking; call off the UI thread.
#[cxx::bridge(namespace = "wasserspiegel")]
mod ffi {
    struct FfiMeasurementPoint {
        pub timestamp_ms: i64,
        pub value: f64,
    }

    struct FfiExternalId {
        pub name: String,
        pub id: String,
    }

    struct FfiStationSummary {
        pub id: String,
        pub name: String,
        pub water: String,
        pub km: f64,
        pub latitude: f64,
        pub longitude: f64,
        pub external_ids: Vec<FfiExternalId>,
    }

    struct FfiRecentStation {
        pub id: String,
        pub name: String,
        pub water: String,
    }

    struct FfiMigrationResult {
        /// "resolved", "unresolved", or "pending"
        pub state: String,
        /// 0 or 1 station when a legacy UUID resolved
        pub resolved_station: Vec<FfiStationSummary>,
        pub recents: Vec<FfiRecentStation>,
        pub catalog_applied: bool,
    }

    struct FfiCachedStations {
        pub stations: Vec<FfiStationSummary>,
        pub fetched_at_ms: i64,
    }

    struct FfiStationMetrics {
        pub station_id: String,
        pub station_name: String,
        pub water: String,
        pub km: f64,
        pub latitude: f64,
        pub longitude: f64,
        pub current_level: f64,
        pub measured_at_ms: i64,
        pub change_1day: f64,
        pub change_3day: f64,
        pub change_7day: f64,
        pub unit: String,
        pub history: Vec<FfiMeasurementPoint>,
        pub fetched_at_ms: i64,
        /// true when this payload came from the local cache
        pub from_cache: bool,
    }

    struct FfiSeriesRange {
        pub min: f64,
        pub max: f64,
    }

    extern "Rust" {
        type CoreClient;

        /// Creates a client. `api_base` e.g. "https://host", `cache_dir`
        /// a writable directory for offline data.
        fn new_client(api_base: String, cache_dir: String) -> Result<Box<CoreClient>>;

        /// Apply changed settings (takes effect immediately; invalid URL
        /// keeps the existing client).
        fn set_config(self: &CoreClient, api_base: String) -> Result<()>;

        /// GET /api/v1/stations/{id}/summary?period=P10D; refreshes cache.
        fn fetch_station(self: &CoreClient, station_id: &str) -> Result<FfiStationMetrics>;

        /// Last cached dashboard payload for a station (offline path).
        fn load_cached_station(self: &CoreClient, station_id: &str) -> Result<FfiStationMetrics>;

        /// GET /api/v1/stations (all pages); refreshes the cache on success.
        fn fetch_stations(self: &CoreClient) -> Result<Vec<FfiStationSummary>>;

        /// Cached full station list (offline path for the picker).
        fn load_cached_stations(self: &CoreClient) -> Result<Vec<FfiStationSummary>>;

        /// Cached full station list plus its fetch timestamp.
        fn load_cached_stations_meta(self: &CoreClient) -> Result<FfiCachedStations>;

        /// Lightweight total station count for connection tests.
        fn fetch_station_count(self: &CoreClient) -> Result<i64>;

        /// Case-insensitive substring filter over name/water/id,
        /// capped at `limit` results. Runs locally.
        fn filter_stations(
            list: &[FfiStationSummary],
            query: &str,
            limit: usize,
        ) -> Vec<FfiStationSummary>;

        /// Slice history to the last `hours_back` hours and downsample
        /// to at most `max_points` (endpoints always kept).
        fn slice_series(
            history: &[FfiMeasurementPoint],
            hours_back: i64,
            max_points: usize,
        ) -> Vec<FfiMeasurementPoint>;

        /// Min/max value of a series (guarded against flat lines).
        fn series_range(history: &[FfiMeasurementPoint]) -> FfiSeriesRange;

        /// Nearest station by great-circle (haversine) distance to the
        /// given coordinates; empty vec if the list is empty or has no
        /// geolocated entries.
        fn nearest_station(
            list: &[FfiStationSummary],
            lat: f64,
            lon: f64,
        ) -> Vec<FfiStationSummary>;

        /// Stable error category extracted from an FFI error string.
        fn error_kind(message: &str) -> String;

        /// Human-readable error message with the kind prefix stripped.
        fn error_message(message: &str) -> String;

        /// True when the id has legacy 8-4-4-4-12 UUID shape.
        fn is_legacy_station_id(id: &str) -> bool;

        /// Pure migration state machine for saved station/recents.
        fn migrate_station_selection(
            saved_id: &str,
            recents: &[FfiRecentStation],
            catalog: &[FfiStationSummary],
            catalog_loaded: bool,
        ) -> FfiMigrationResult;
    }
}

pub struct CoreClient {
    /// Arc so network calls snapshot the client and never hold the lock
    /// (nor block `set_config`) for the duration of blocking I/O.
    client: RwLock<Arc<Client>>,
    cache: Cache,
}

/// Recover from lock poisoning instead of panicking on every later call -
/// one panicked worker must not take down the whole app.
fn read_client(lock: &RwLock<Arc<Client>>) -> Arc<Client> {
    lock.read().unwrap_or_else(|e| e.into_inner()).clone()
}

impl From<MeasurementPoint> for ffi::FfiMeasurementPoint {
    fn from(p: MeasurementPoint) -> Self {
        ffi::FfiMeasurementPoint {
            timestamp_ms: p.timestamp_ms,
            value: p.value,
        }
    }
}

impl From<&ExternalId> for ffi::FfiExternalId {
    fn from(e: &ExternalId) -> Self {
        ffi::FfiExternalId {
            name: e.name.clone(),
            id: e.id.clone(),
        }
    }
}

impl From<&ffi::FfiExternalId> for ExternalId {
    fn from(e: &ffi::FfiExternalId) -> Self {
        ExternalId {
            name: e.name.clone(),
            id: e.id.clone(),
        }
    }
}

impl From<&StationSummary> for ffi::FfiStationSummary {
    fn from(s: &StationSummary) -> Self {
        ffi::FfiStationSummary {
            id: s.id.clone(),
            name: s.name.clone(),
            water: s.water.clone(),
            km: s.km,
            latitude: s.latitude,
            longitude: s.longitude,
            external_ids: s.external_ids.iter().map(Into::into).collect(),
        }
    }
}

impl From<&ffi::FfiStationSummary> for StationSummary {
    fn from(s: &ffi::FfiStationSummary) -> Self {
        StationSummary {
            id: s.id.clone(),
            name: s.name.clone(),
            water: s.water.clone(),
            km: s.km,
            latitude: s.latitude,
            longitude: s.longitude,
            external_ids: s.external_ids.iter().map(Into::into).collect(),
        }
    }
}

impl From<&RecentStation> for ffi::FfiRecentStation {
    fn from(r: &RecentStation) -> Self {
        ffi::FfiRecentStation {
            id: r.id.clone(),
            name: r.name.clone(),
            water: r.water.clone(),
        }
    }
}

impl From<&ffi::FfiRecentStation> for RecentStation {
    fn from(r: &ffi::FfiRecentStation) -> Self {
        RecentStation {
            id: r.id.clone(),
            name: r.name.clone(),
            water: r.water.clone(),
        }
    }
}

impl StationMetrics {
    fn into_ffi(self, from_cache: bool) -> ffi::FfiStationMetrics {
        ffi::FfiStationMetrics {
            station_id: self.station_id,
            station_name: self.station_name,
            water: self.water,
            km: self.km,
            latitude: self.latitude,
            longitude: self.longitude,
            current_level: self.current_level,
            measured_at_ms: self.measured_at_ms,
            change_1day: self.change_1day,
            change_3day: self.change_3day,
            change_7day: self.change_7day,
            unit: self.unit,
            history: self.history.into_iter().map(Into::into).collect(),
            fetched_at_ms: self.fetched_at_ms,
            from_cache,
        }
    }
}

fn new_client(api_base: String, cache_dir: String) -> CoreResult<Box<CoreClient>> {
    let client = Client::new(api_base)?;
    let mut cache = Cache::default();
    cache.set_dir(cache_dir);
    Ok(Box::new(CoreClient {
        client: RwLock::new(Arc::new(client)),
        cache,
    }))
}

impl CoreClient {
    fn set_config(&self, api_base: String) -> CoreResult<()> {
        // validate first; on error the working client stays in place
        let next = Client::new(api_base)?;
        *self.client.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(next);
        Ok(())
    }

    fn fetch_station(&self, station_id: &str) -> CoreResult<ffi::FfiStationMetrics> {
        let client = read_client(&self.client);
        let metrics = client.fetch_station(station_id)?;
        if let Err(e) = self.cache.store_station_metrics(&metrics) {
            log_cache_failure("station metrics", &e);
        }
        Ok(metrics.into_ffi(false))
    }

    fn load_cached_station(&self, station_id: &str) -> CoreResult<ffi::FfiStationMetrics> {
        let (metrics, _) = self.cache.load_station_metrics(station_id)?;
        Ok(metrics.into_ffi(true))
    }

    fn fetch_stations(&self) -> CoreResult<Vec<ffi::FfiStationSummary>> {
        let client = read_client(&self.client);
        let stations = client.list_stations()?;
        if let Err(e) = self.cache.store_stations(&stations) {
            log_cache_failure("station list", &e);
        }
        Ok(stations.iter().map(Into::into).collect())
    }

    fn load_cached_stations(&self) -> CoreResult<Vec<ffi::FfiStationSummary>> {
        let (stations, _) = self.cache.load_stations()?;
        Ok(stations.iter().map(Into::into).collect())
    }

    fn load_cached_stations_meta(&self) -> CoreResult<ffi::FfiCachedStations> {
        let (stations, fetched_at_ms) = self.cache.load_stations()?;
        Ok(ffi::FfiCachedStations {
            stations: stations.iter().map(Into::into).collect(),
            fetched_at_ms,
        })
    }

    fn fetch_station_count(&self) -> CoreResult<i64> {
        let client = read_client(&self.client);
        client.fetch_station_count()
    }
}

fn filter_stations(
    list: &[ffi::FfiStationSummary],
    query: &str,
    limit: usize,
) -> Vec<ffi::FfiStationSummary> {
    let q = query.trim().to_lowercase();
    let mut out = Vec::new();
    if q.is_empty() {
        return out;
    }
    for s in list {
        let hay = format!("{} {} {}", s.name, s.water, s.id).to_lowercase();
        if hay.contains(&q) {
            out.push(ffi::FfiStationSummary::from(&StationSummary::from(s)));
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

fn slice_series(
    history: &[ffi::FfiMeasurementPoint],
    hours_back: i64,
    max_points: usize,
) -> Vec<ffi::FfiMeasurementPoint> {
    let owned: Vec<MeasurementPoint> = history
        .iter()
        .map(|p| MeasurementPoint {
            timestamp_ms: p.timestamp_ms,
            value: p.value,
        })
        .collect();
    graph::slice_series(&owned, hours_back, max_points)
        .into_iter()
        .map(Into::into)
        .collect()
}

fn series_range(history: &[ffi::FfiMeasurementPoint]) -> ffi::FfiSeriesRange {
    let owned: Vec<MeasurementPoint> = history
        .iter()
        .map(|p| MeasurementPoint {
            timestamp_ms: p.timestamp_ms,
            value: p.value,
        })
        .collect();
    let (min, max) = graph::value_range(&owned);
    ffi::FfiSeriesRange { min, max }
}

fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const R: f64 = 6371.0;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * R * a.sqrt().atan2((1.0 - a).sqrt())
}

fn nearest_station(
    list: &[ffi::FfiStationSummary],
    lat: f64,
    lon: f64,
) -> Vec<ffi::FfiStationSummary> {
    let mut best: Option<&ffi::FfiStationSummary> = None;
    let mut best_d = f64::MAX;
    for s in list {
        if !s.latitude.is_finite() || !s.longitude.is_finite() {
            continue;
        }
        let d = haversine_km(lat, lon, s.latitude, s.longitude);
        if d < best_d {
            best_d = d;
            best = Some(s);
        }
    }
    match best {
        Some(s) => vec![ffi::FfiStationSummary::from(&StationSummary::from(s))],
        None => Vec::new(),
    }
}

fn error_kind(message: &str) -> String {
    crate::error::error_kind(message)
}

fn error_message(message: &str) -> String {
    crate::error::error_message(message)
}

fn is_legacy_station_id(id: &str) -> bool {
    migration::is_legacy_uuid(id)
}

fn migrate_station_selection(
    saved_id: &str,
    recents: &[ffi::FfiRecentStation],
    catalog: &[ffi::FfiStationSummary],
    catalog_loaded: bool,
) -> ffi::FfiMigrationResult {
    let parsed_recents: Vec<RecentStation> = recents.iter().map(Into::into).collect();
    let parsed_catalog: Vec<StationSummary> = catalog.iter().map(Into::into).collect();
    let catalog_ref = if catalog_loaded {
        Some(parsed_catalog.as_slice())
    } else {
        None
    };
    let result = migration::migrate_selection(saved_id, &parsed_recents, catalog_ref);
    let state = match result.state {
        MigrationState::Resolved => "resolved",
        MigrationState::Unresolved => "unresolved",
        MigrationState::Pending => "pending",
    };
    ffi::FfiMigrationResult {
        state: state.to_string(),
        resolved_station: result
            .resolved
            .as_ref()
            .map(ffi::FfiStationSummary::from)
            .into_iter()
            .collect(),
        recents: result.recents.iter().map(Into::into).collect(),
        catalog_applied: result.catalog_applied,
    }
}

fn log_cache_failure(what: &str, e: &CoreError) {
    eprintln!("wasserspiegel-core: failed to store {what} cache: {e}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station(id: &str, lat: f64, lon: f64, ext: &str) -> ffi::FfiStationSummary {
        ffi::FfiStationSummary {
            id: id.into(),
            name: id.to_uppercase(),
            water: "RIVER".into(),
            km: f64::NAN,
            latitude: lat,
            longitude: lon,
            external_ids: vec![ffi::FfiExternalId {
                name: "pegelonline".into(),
                id: ext.into(),
            }],
        }
    }

    #[test]
    fn nearest_skips_non_finite_coordinates_and_keeps_external_ids() {
        let list = vec![
            station("missing", f64::NAN, f64::NAN, "u1"),
            station("near", 49.5, 8.5, "u2"),
            station("far", 50.0, 9.0, "u3"),
        ];
        let nearest = nearest_station(&list, 49.49, 8.46);
        assert_eq!(nearest.len(), 1);
        assert_eq!(nearest[0].id, "near");
        assert_eq!(nearest[0].external_ids[0].id, "u2");
    }

    #[test]
    fn migration_ffi_resolves_pending_and_unresolved() {
        let recents = vec![ffi::FfiRecentStation {
            id: "57090802-c51a-4d09-8340-b4453cd0e1f5".into(),
            name: "OLD".into(),
            water: "RHEIN".into(),
        }];
        let catalog = vec![station(
            "rhein-mannheim",
            49.5,
            8.5,
            "57090802-c51a-4d09-8340-b4453cd0e1f5",
        )];

        let pending = migrate_station_selection(
            "57090802-c51a-4d09-8340-b4453cd0e1f5",
            &recents,
            &catalog,
            false,
        );
        assert_eq!(pending.state, "pending");
        assert!(pending.resolved_station.is_empty());
        assert!(!pending.catalog_applied);
        assert!(pending.recents.is_empty());

        let resolved = migrate_station_selection(
            "57090802-c51a-4d09-8340-b4453cd0e1f5",
            &recents,
            &catalog,
            true,
        );
        assert_eq!(resolved.state, "resolved");
        assert_eq!(resolved.resolved_station[0].id, "rhein-mannheim");
        assert_eq!(resolved.recents[0].id, "rhein-mannheim");

        let unresolved = migrate_station_selection(
            "00000000-0000-0000-0000-000000000000",
            &recents,
            &catalog,
            true,
        );
        assert_eq!(unresolved.state, "unresolved");
        assert!(unresolved.resolved_station.is_empty());
    }

    #[test]
    fn error_helpers_roundtrip() {
        let err = CoreError::RateLimited("slow down".into());
        let text = err.to_string();
        assert_eq!(error_kind(&text), "rate_limited");
        assert_eq!(error_message(&text), "rate limited: slow down");
    }
}
