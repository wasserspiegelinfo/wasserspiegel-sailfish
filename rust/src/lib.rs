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
use domain::{
    MapOverview, MapStation, MeasurementPoint, StationMetrics, StationSummary, WaterOverview,
};
use error::{CoreError, CoreResult};
use migration::{MigrationState, RecentStation};
use models::{ExternalId, NavigationState, StationCharacteristic};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};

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
        pub persisted_recents: Vec<FfiRecentStation>,
        pub catalog_applied: bool,
    }

    struct FfiFavoriteMigrationResult {
        pub favorites: Vec<FfiRecentStation>,
        pub persisted_favorites: Vec<FfiRecentStation>,
        pub catalog_applied: bool,
        pub has_pending_legacy: bool,
    }

    struct FfiCachedStations {
        pub stations: Vec<FfiStationSummary>,
        pub fetched_at_ms: i64,
    }

    struct FfiCharacteristic {
        pub shortname: String,
        pub longname: String,
        pub unit: String,
        pub value: f64,
        pub occurrences: Vec<String>,
        pub timespan_start: String,
        pub timespan_end: String,
        pub valid_from: String,
    }

    struct FfiNavigationState {
        pub state_mnw_mhw: String,
        pub state_nsw_hsw: String,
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
        pub datum: String,
        pub history: Vec<FfiMeasurementPoint>,
        pub characteristics: Vec<FfiCharacteristic>,
        pub navigation_state: FfiNavigationState,
        pub upstream_same_water_station_id: String,
        pub downstream_same_water_station_id: String,
        pub fetched_at_ms: i64,
        /// true when this payload came from the local cache
        pub from_cache: bool,
    }

    struct FfiSeriesRange {
        pub min: f64,
        pub max: f64,
    }

    struct FfiChartThreshold {
        pub shortname: String,
        pub value: f64,
    }

    struct FfiChartWindow {
        pub has_window: bool,
        pub min: f64,
        pub max: f64,
        pub thresholds: Vec<FfiChartThreshold>,
    }

    struct FfiMapStation {
        pub id: String,
        pub name: String,
        pub water: String,
        pub km: f64,
        pub latitude: f64,
        pub longitude: f64,
        pub is_active: bool,
        pub is_collectable: bool,
        pub is_stale: bool,
        pub datum: String,
        pub has_latest: bool,
        pub latest_value: f64,
        pub measured_at_ms: i64,
        pub unit: String,
        pub change_1day: f64,
        pub change_3day: f64,
        pub change_7day: f64,
        pub has_stats: bool,
        pub stats_min: f64,
        pub stats_max: f64,
        pub stats_start_ms: i64,
        pub stats_end_ms: i64,
        pub stats_observation_count: i64,
        pub trend_status: String,
        pub level_status: String,
        pub range_status: String,
        pub marker_state: String,
    }

    struct FfiMapOverview {
        pub generated_at_ms: i64,
        pub fetched_at_ms: i64,
        pub period: String,
        pub unit: String,
        pub from_cache: bool,
        pub stations: Vec<FfiMapStation>,
    }

    struct FfiWaterOverview {
        pub water: String,
        pub generated_at_ms: i64,
        pub fetched_at_ms: i64,
        pub period: String,
        pub unit: String,
        pub from_cache: bool,
        pub stations: Vec<FfiMapStation>,
    }

    struct FfiNearestMapStation {
        pub id: String,
        pub name: String,
        pub water: String,
        pub distance_km: f64,
    }

    struct FfiNearbyStation {
        pub id: String,
        pub name: String,
        pub water: String,
        pub latitude: f64,
        pub longitude: f64,
        pub distance_km: f64,
    }

    struct FfiWaterSearchResult {
        pub results: Vec<String>,
        pub suggestions: bool,
    }

    extern "Rust" {
        type CoreClient;

        /// Creates a client. `api_base` e.g. "https://host", `cache_dir`
        /// a writable directory for offline data.
        fn new_client(api_base: String, cache_dir: String) -> Result<Box<CoreClient>>;

        /// Apply changed settings (takes effect immediately; invalid URL
        /// keeps the existing client).
        fn set_config(self: &CoreClient, api_base: String) -> Result<()>;

        /// Normalized API base currently used by this client.
        fn api_base(self: &CoreClient) -> String;

        /// GET /api/v1/stations/{id}/summary?period=P10D; does not write cache.
        fn fetch_station(self: &CoreClient, station_id: &str) -> Result<FfiStationMetrics>;

        /// Persist a previously fetched validated summary in the base-scoped
        /// cache; stale token commits for the same station/base are ignored.
        fn store_cached_station(self: &CoreClient, metrics: &FfiStationMetrics, token: u64);

        /// True when a cover payload should be refreshed at now_ms.
        fn cover_refresh_due(last_refresh_ms: i64, now_ms: i64, interval_ms: i64) -> bool;

        /// Last cached dashboard payload for a station (offline path).
        fn load_cached_station(self: &CoreClient, station_id: &str) -> Result<FfiStationMetrics>;

        /// GET /api/v1/stations (all pages); does not write cache.
        fn fetch_stations(self: &CoreClient) -> Result<Vec<FfiStationSummary>>;

        /// Persist a previously fetched complete catalog (best-effort).
        fn store_cached_stations(self: &CoreClient, stations: &[FfiStationSummary]);

        /// Cached full station list (offline path for the picker).
        fn load_cached_stations(self: &CoreClient) -> Result<Vec<FfiStationSummary>>;

        /// Cached full station list plus its fetch timestamp.
        fn load_cached_stations_meta(self: &CoreClient) -> Result<FfiCachedStations>;

        /// GET /api/v1/map/overview?period=P90D; refreshes cache on success.
        fn fetch_map_overview(self: &CoreClient) -> Result<FfiMapOverview>;

        /// Last cached map overview for the configured API base (offline path).
        fn load_cached_map_overview(self: &CoreClient) -> Result<FfiMapOverview>;

        /// GET /api/v1/waters/{water}/overview?period=P10D; does not write cache.
        fn fetch_water_overview(self: &CoreClient, water: &str) -> Result<FfiWaterOverview>;

        /// Persist a previously fetched validated water overview in the
        /// base+exact-request-scoped cache (best-effort).
        fn store_water_overview(
            self: &CoreClient,
            requested_water: &str,
            overview: &FfiWaterOverview,
        );

        /// Last cached water overview for the configured base/exact request.
        fn load_cached_water_overview(
            self: &CoreClient,
            requested_water: &str,
        ) -> Result<FfiWaterOverview>;

        /// Lightweight total station count for connection tests.
        fn fetch_station_count(self: &CoreClient) -> Result<i64>;

        /// Case-insensitive substring filter over name/water/id,
        /// capped at `limit` results. Runs locally.
        fn filter_stations(
            list: &[FfiStationSummary],
            query: &str,
            limit: usize,
        ) -> Vec<FfiStationSummary>;

        /// Catalog-derived water search: suggestions for short queries,
        /// Unicode-case-folded substring matches for 2+ trimmed characters.
        fn search_waters(
            list: &[FfiStationSummary],
            favorites: &[FfiRecentStation],
            query: &str,
            seed: u64,
            suggestion_limit: u32,
        ) -> FfiWaterSearchResult;

        /// Slice history to the last `hours_back` hours and downsample
        /// to at most `max_points` (endpoints always kept).
        fn slice_series(
            history: &[FfiMeasurementPoint],
            hours_back: i64,
            max_points: usize,
        ) -> Vec<FfiMeasurementPoint>;

        /// Min/max value of a series (guarded against flat lines).
        fn series_range(history: &[FfiMeasurementPoint]) -> FfiSeriesRange;

        /// Shared case-insensitive/unit-compatible gauge-height classifier.
        fn is_gauge_height_characteristic(shortname: &str, unit: &str, expected_unit: &str)
            -> bool;

        /// Contextual chart axis and nearby gauge-height thresholds.
        fn station_chart_window(
            history: &[FfiMeasurementPoint],
            series_min: f64,
            series_max: f64,
            unit: &str,
            characteristics: &[FfiCharacteristic],
        ) -> FfiChartWindow;

        /// Top-N nearest geolocated stations sorted by distance then ID.
        fn nearest_stations(
            list: &[FfiStationSummary],
            lat: f64,
            lon: f64,
            limit: u32,
        ) -> Vec<FfiNearbyStation>;

        /// Classify a fix timestamp as "fresh", "hint", or "invalid".
        fn classify_location_fix(
            fix_timestamp_ms: i64,
            request_started_ms: i64,
            now_ms: i64,
        ) -> String;

        /// True when a last-known timestamp is within the 5-minute hint age.
        fn last_known_hint_allowed(timestamp_ms: i64, now_ms: i64) -> bool;

        /// True when candidate timestamp is strictly newer than existing.
        fn hint_is_newer(candidate_timestamp_ms: i64, existing_timestamp_ms: i64) -> bool;

        /// True when the overview cache is missing, older than one hour, or
        /// has a negative age (clock skew).
        fn map_overview_needs_refresh(fetched_at_ms: i64, now_ms: i64) -> bool;

        /// Returns "fresh", "stale", or "failed" for map freshness display.
        fn map_freshness_state(fetched_at_ms: i64, now_ms: i64, refresh_failed: bool) -> String;

        /// Build neutral map stations from cached station summaries.
        fn catalog_to_map_stations(list: &[FfiStationSummary]) -> Vec<FfiMapStation>;

        /// Nearest displayed map station by great-circle distance; empty vec
        /// when no displayed station has finite coordinates.
        fn nearest_map_station(
            list: &[FfiMapStation],
            lat: f64,
            lon: f64,
        ) -> Vec<FfiNearestMapStation>;

        /// Stable error category extracted from an FFI error string.
        fn error_kind(message: &str) -> String;

        /// Human-readable error message with the kind prefix stripped.
        fn error_message(message: &str) -> String;

        /// True when the id has legacy 8-4-4-4-12 UUID shape.
        fn is_legacy_station_id(id: &str) -> bool;

        /// True when the id matches the client's station-ID validation rules.
        fn is_valid_station_id(id: &str) -> bool;

        /// Pure migration state machine for saved station/recents.
        fn migrate_station_selection(
            saved_id: &str,
            recents: &[FfiRecentStation],
            catalog: &[FfiStationSummary],
            catalog_loaded: bool,
            catalog_complete: bool,
        ) -> FfiMigrationResult;

        /// Pure favorite migration; hides pending legacy entries while no
        /// complete non-empty catalog is available.
        fn migrate_favorites(
            favorites: &[FfiRecentStation],
            catalog: &[FfiStationSummary],
            catalog_loaded: bool,
            catalog_complete: bool,
        ) -> FfiFavoriteMigrationResult;

        /// Resolve a legacy UUID station ID through the catalog (0 or 1 item).
        fn resolve_legacy_station_id(
            id: &str,
            catalog: &[FfiStationSummary],
            catalog_loaded: bool,
        ) -> Vec<FfiStationSummary>;

        /// Resolve canonical navigation metadata from authoritative metadata
        /// and recent/favorite hints (0 or 1 item). Hints never change the ID
        /// spelling.
        fn resolve_station_metadata(
            id: &str,
            authoritative: &[FfiRecentStation],
            hints: &[FfiRecentStation],
        ) -> Vec<FfiRecentStation>;

        /// Merge last, recents, and favorites in order, dedupe
        /// case-insensitively, and cap at `limit`.
        fn merge_quick_access(
            last: &[FfiRecentStation],
            recents: &[FfiRecentStation],
            favorites: &[FfiRecentStation],
            limit: u32,
        ) -> Vec<FfiRecentStation>;
    }
}

pub struct CoreClient {
    /// Arc so network calls snapshot the client and never hold the lock
    /// (nor block `set_config`) for the duration of blocking I/O.
    client: RwLock<Arc<Client>>,
    cache: Cache,
    commit_tokens: Mutex<HashMap<(String, String), u64>>,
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

impl From<&StationCharacteristic> for ffi::FfiCharacteristic {
    fn from(c: &StationCharacteristic) -> Self {
        ffi::FfiCharacteristic {
            shortname: c.shortname.clone(),
            longname: c.longname.clone(),
            unit: c.unit.clone(),
            value: c.value,
            occurrences: c.occurrences.clone(),
            timespan_start: c.timespan_start.clone().unwrap_or_default(),
            timespan_end: c.timespan_end.clone().unwrap_or_default(),
            valid_from: c.valid_from.clone().unwrap_or_default(),
        }
    }
}

impl From<&ffi::FfiCharacteristic> for StationCharacteristic {
    fn from(c: &ffi::FfiCharacteristic) -> Self {
        StationCharacteristic {
            shortname: c.shortname.clone(),
            longname: c.longname.clone(),
            unit: c.unit.clone(),
            value: c.value,
            occurrences: c.occurrences.clone(),
            timespan_start: (!c.timespan_start.is_empty()).then(|| c.timespan_start.clone()),
            timespan_end: (!c.timespan_end.is_empty()).then(|| c.timespan_end.clone()),
            valid_from: (!c.valid_from.is_empty()).then(|| c.valid_from.clone()),
        }
    }
}

impl From<&NavigationState> for ffi::FfiNavigationState {
    fn from(n: &NavigationState) -> Self {
        ffi::FfiNavigationState {
            state_mnw_mhw: n.state_mnw_mhw.clone(),
            state_nsw_hsw: n.state_nsw_hsw.clone(),
        }
    }
}

impl From<&ffi::FfiNavigationState> for NavigationState {
    fn from(n: &ffi::FfiNavigationState) -> Self {
        NavigationState {
            state_mnw_mhw: n.state_mnw_mhw.clone(),
            state_nsw_hsw: n.state_nsw_hsw.clone(),
        }
    }
}

impl From<&ffi::FfiStationMetrics> for StationMetrics {
    fn from(m: &ffi::FfiStationMetrics) -> Self {
        StationMetrics {
            station_id: m.station_id.clone(),
            station_name: m.station_name.clone(),
            water: m.water.clone(),
            km: m.km,
            latitude: m.latitude,
            longitude: m.longitude,
            current_level: m.current_level,
            measured_at_ms: m.measured_at_ms,
            change_1day: m.change_1day,
            change_3day: m.change_3day,
            change_7day: m.change_7day,
            unit: m.unit.clone(),
            datum: m.datum.clone(),
            history: m
                .history
                .iter()
                .map(|p| MeasurementPoint {
                    timestamp_ms: p.timestamp_ms,
                    value: p.value,
                })
                .collect(),
            characteristics: m
                .characteristics
                .iter()
                .map(StationCharacteristic::from)
                .collect(),
            navigation_state: NavigationState::from(&m.navigation_state),
            upstream_same_water_station_id: (!m.upstream_same_water_station_id.is_empty())
                .then(|| m.upstream_same_water_station_id.clone()),
            downstream_same_water_station_id: (!m.downstream_same_water_station_id.is_empty())
                .then(|| m.downstream_same_water_station_id.clone()),
            fetched_at_ms: m.fetched_at_ms,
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

impl From<&MapStation> for ffi::FfiMapStation {
    fn from(s: &MapStation) -> Self {
        ffi::FfiMapStation {
            id: s.id.clone(),
            name: s.name.clone(),
            water: s.water.clone(),
            km: s.km,
            latitude: s.latitude,
            longitude: s.longitude,
            is_active: s.is_active,
            is_collectable: s.is_collectable,
            is_stale: s.is_stale,
            datum: s.datum.clone(),
            has_latest: s.has_latest,
            latest_value: s.latest_value,
            measured_at_ms: s.measured_at_ms,
            unit: s.unit.clone(),
            change_1day: s.change_1day,
            change_3day: s.change_3day,
            change_7day: s.change_7day,
            has_stats: s.has_stats,
            stats_min: s.stats_min,
            stats_max: s.stats_max,
            stats_start_ms: s.stats_start_ms,
            stats_end_ms: s.stats_end_ms,
            stats_observation_count: s.stats_observation_count,
            trend_status: s.trend_status.clone(),
            level_status: s.level_status.clone(),
            range_status: s.range_status.clone(),
            marker_state: s.marker_state.clone(),
        }
    }
}

fn map_overview_to_ffi(overview: &MapOverview, from_cache: bool) -> ffi::FfiMapOverview {
    ffi::FfiMapOverview {
        generated_at_ms: overview.generated_at_ms,
        fetched_at_ms: overview.fetched_at_ms,
        period: overview.period.clone(),
        unit: overview.unit.clone(),
        from_cache,
        stations: overview.stations.iter().map(Into::into).collect(),
    }
}

fn water_overview_to_ffi(overview: &WaterOverview, from_cache: bool) -> ffi::FfiWaterOverview {
    ffi::FfiWaterOverview {
        water: overview.water.clone(),
        generated_at_ms: overview.generated_at_ms,
        fetched_at_ms: overview.fetched_at_ms,
        period: overview.period.clone(),
        unit: overview.unit.clone(),
        from_cache,
        stations: overview.stations.iter().map(Into::into).collect(),
    }
}

impl From<&ffi::FfiMapStation> for MapStation {
    fn from(s: &ffi::FfiMapStation) -> Self {
        MapStation {
            id: s.id.clone(),
            name: s.name.clone(),
            water: s.water.clone(),
            km: s.km,
            latitude: s.latitude,
            longitude: s.longitude,
            is_active: s.is_active,
            is_collectable: s.is_collectable,
            is_stale: s.is_stale,
            datum: s.datum.clone(),
            has_latest: s.has_latest,
            latest_value: s.latest_value,
            measured_at_ms: s.measured_at_ms,
            unit: s.unit.clone(),
            change_1day: s.change_1day,
            change_3day: s.change_3day,
            change_7day: s.change_7day,
            has_stats: s.has_stats,
            stats_min: s.stats_min,
            stats_max: s.stats_max,
            stats_start_ms: s.stats_start_ms,
            stats_end_ms: s.stats_end_ms,
            stats_observation_count: s.stats_observation_count,
            trend_status: s.trend_status.clone(),
            level_status: s.level_status.clone(),
            range_status: s.range_status.clone(),
            marker_state: s.marker_state.clone(),
        }
    }
}

impl From<&ffi::FfiWaterOverview> for WaterOverview {
    fn from(overview: &ffi::FfiWaterOverview) -> Self {
        WaterOverview {
            water: overview.water.clone(),
            generated_at_ms: overview.generated_at_ms,
            fetched_at_ms: overview.fetched_at_ms,
            period: overview.period.clone(),
            unit: overview.unit.clone(),
            stations: overview.stations.iter().map(Into::into).collect(),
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
            datum: self.datum,
            history: self.history.into_iter().map(Into::into).collect(),
            characteristics: self.characteristics.iter().map(Into::into).collect(),
            navigation_state: ffi::FfiNavigationState::from(&self.navigation_state),
            upstream_same_water_station_id: self.upstream_same_water_station_id.unwrap_or_default(),
            downstream_same_water_station_id: self
                .downstream_same_water_station_id
                .unwrap_or_default(),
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
        commit_tokens: Mutex::new(HashMap::new()),
    }))
}

impl CoreClient {
    fn set_config(&self, api_base: String) -> CoreResult<()> {
        // validate first; on error the working client stays in place
        let next = Client::new(api_base)?;
        *self.client.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(next);
        Ok(())
    }

    fn api_base(&self) -> String {
        read_client(&self.client).api_base().to_string()
    }

    fn fetch_station(&self, station_id: &str) -> CoreResult<ffi::FfiStationMetrics> {
        let client = read_client(&self.client);
        let metrics = client.fetch_station(station_id)?;
        Ok(metrics.into_ffi(false))
    }

    fn store_cached_station(&self, metrics: &ffi::FfiStationMetrics, token: u64) {
        let api_base = read_client(&self.client).api_base().to_string();
        {
            let mut tokens = self.commit_tokens.lock().unwrap_or_else(|e| e.into_inner());
            let key = (api_base.clone(), metrics.station_id.clone());
            if tokens.get(&key).is_some_and(|last| *last > token) {
                return;
            }
            tokens.insert(key, token);
        }
        let metrics = StationMetrics::from(metrics);
        if let Err(e) = self.cache.store_station_metrics(&metrics, &api_base) {
            log_cache_failure("station metrics", &e);
        }
    }

    fn load_cached_station(&self, station_id: &str) -> CoreResult<ffi::FfiStationMetrics> {
        let api_base = read_client(&self.client).api_base().to_string();
        let (metrics, _) = self.cache.load_station_metrics(station_id, &api_base)?;
        Ok(metrics.into_ffi(true))
    }

    fn fetch_stations(&self) -> CoreResult<Vec<ffi::FfiStationSummary>> {
        let client = read_client(&self.client);
        let stations = client.list_stations()?;
        if stations.is_empty() {
            return Err(CoreError::IncompleteCatalog(
                "station catalog was empty".into(),
            ));
        }
        Ok(stations.iter().map(Into::into).collect())
    }

    fn store_cached_stations(&self, stations: &[ffi::FfiStationSummary]) {
        let api_base = read_client(&self.client).api_base().to_string();
        let owned: Vec<StationSummary> = stations.iter().map(Into::into).collect();
        if let Err(e) = self.cache.store_stations(&owned, &api_base) {
            log_cache_failure("station list", &e);
        }
    }

    fn load_cached_stations(&self) -> CoreResult<Vec<ffi::FfiStationSummary>> {
        let client = read_client(&self.client);
        let (stations, _) = self.cache.load_stations(client.api_base())?;
        Ok(stations.iter().map(Into::into).collect())
    }

    fn load_cached_stations_meta(&self) -> CoreResult<ffi::FfiCachedStations> {
        let client = read_client(&self.client);
        let (stations, fetched_at_ms) = self.cache.load_stations(client.api_base())?;
        Ok(ffi::FfiCachedStations {
            stations: stations.iter().map(Into::into).collect(),
            fetched_at_ms,
        })
    }

    fn fetch_station_count(&self) -> CoreResult<i64> {
        let client = read_client(&self.client);
        client.fetch_station_count()
    }

    fn fetch_map_overview(&self) -> CoreResult<ffi::FfiMapOverview> {
        let client = read_client(&self.client);
        let overview = client.fetch_map_overview()?;
        if let Err(e) = self.cache.store_map_overview(&overview, client.api_base()) {
            log_cache_failure("map overview", &e);
        }
        Ok(map_overview_to_ffi(&overview, false))
    }

    fn load_cached_map_overview(&self) -> CoreResult<ffi::FfiMapOverview> {
        let api_base = read_client(&self.client).api_base().to_string();
        let overview = self.cache.load_map_overview(&api_base)?;
        Ok(map_overview_to_ffi(&overview, true))
    }

    fn fetch_water_overview(&self, water: &str) -> CoreResult<ffi::FfiWaterOverview> {
        let client = read_client(&self.client);
        let overview = client.fetch_water_overview(water)?;
        Ok(water_overview_to_ffi(&overview, false))
    }

    fn store_water_overview(&self, requested_water: &str, overview: &ffi::FfiWaterOverview) {
        let api_base = read_client(&self.client).api_base().to_string();
        let overview = WaterOverview::from(overview);
        if let Err(e) = self
            .cache
            .store_water_overview(requested_water, &overview, &api_base)
        {
            log_cache_failure("water overview", &e);
        }
    }

    fn load_cached_water_overview(
        &self,
        requested_water: &str,
    ) -> CoreResult<ffi::FfiWaterOverview> {
        let api_base = read_client(&self.client).api_base().to_string();
        let overview = self.cache.load_water_overview(requested_water, &api_base)?;
        Ok(water_overview_to_ffi(&overview, true))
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

fn search_waters(
    list: &[ffi::FfiStationSummary],
    favorites: &[ffi::FfiRecentStation],
    query: &str,
    seed: u64,
    suggestion_limit: u32,
) -> ffi::FfiWaterSearchResult {
    let stations: Vec<StationSummary> = list.iter().map(Into::into).collect();
    let favorite_records: Vec<RecentStation> = favorites.iter().map(Into::into).collect();
    let outcome = crate::domain::search_waters(
        &stations,
        &favorite_records,
        query,
        seed,
        suggestion_limit as usize,
    );
    ffi::FfiWaterSearchResult {
        results: outcome.results,
        suggestions: outcome.suggestions,
    }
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

fn is_gauge_height_characteristic(shortname: &str, unit: &str, expected_unit: &str) -> bool {
    graph::is_gauge_height_characteristic(shortname, unit, expected_unit)
}

fn station_chart_window(
    history: &[ffi::FfiMeasurementPoint],
    series_min: f64,
    series_max: f64,
    unit: &str,
    characteristics: &[ffi::FfiCharacteristic],
) -> ffi::FfiChartWindow {
    let owned: Vec<MeasurementPoint> = history
        .iter()
        .map(|p| MeasurementPoint {
            timestamp_ms: p.timestamp_ms,
            value: p.value,
        })
        .collect();
    let chars: Vec<StationCharacteristic> = characteristics.iter().map(Into::into).collect();
    match graph::station_chart_window(&owned, series_min, series_max, unit, &chars) {
        Some(window) => ffi::FfiChartWindow {
            has_window: true,
            min: window.min,
            max: window.max,
            thresholds: window
                .thresholds
                .into_iter()
                .map(|t| ffi::FfiChartThreshold {
                    shortname: t.shortname,
                    value: t.value,
                })
                .collect(),
        },
        None => ffi::FfiChartWindow {
            has_window: false,
            min: 0.0,
            max: 0.0,
            thresholds: Vec::new(),
        },
    }
}

fn map_overview_needs_refresh(fetched_at_ms: i64, now_ms: i64) -> bool {
    crate::domain::map_overview_needs_refresh(fetched_at_ms, now_ms)
}

fn nearest_stations(
    list: &[ffi::FfiStationSummary],
    lat: f64,
    lon: f64,
    limit: u32,
) -> Vec<ffi::FfiNearbyStation> {
    let parsed: Vec<StationSummary> = list.iter().map(Into::into).collect();
    crate::domain::nearest_stations(&parsed, lat, lon, limit as usize)
        .into_iter()
        .map(|s| ffi::FfiNearbyStation {
            id: s.id,
            name: s.name,
            water: s.water,
            latitude: s.latitude,
            longitude: s.longitude,
            distance_km: s.distance_km,
        })
        .collect()
}

fn classify_location_fix(fix_timestamp_ms: i64, request_started_ms: i64, now_ms: i64) -> String {
    crate::domain::classify_location_fix(fix_timestamp_ms, request_started_ms, now_ms)
}

fn last_known_hint_allowed(timestamp_ms: i64, now_ms: i64) -> bool {
    crate::domain::last_known_hint_allowed(timestamp_ms, now_ms)
}

fn hint_is_newer(candidate_timestamp_ms: i64, existing_timestamp_ms: i64) -> bool {
    crate::domain::hint_is_newer(candidate_timestamp_ms, existing_timestamp_ms)
}

fn map_freshness_state(fetched_at_ms: i64, now_ms: i64, refresh_failed: bool) -> String {
    crate::domain::map_freshness_state(fetched_at_ms, now_ms, refresh_failed)
}

fn catalog_to_map_stations(list: &[ffi::FfiStationSummary]) -> Vec<ffi::FfiMapStation> {
    let parsed: Vec<StationSummary> = list.iter().map(Into::into).collect();
    crate::domain::catalog_to_map_stations(&parsed)
        .iter()
        .map(Into::into)
        .collect()
}

fn nearest_map_station(
    list: &[ffi::FfiMapStation],
    lat: f64,
    lon: f64,
) -> Vec<ffi::FfiNearestMapStation> {
    if !lat.is_finite() || !lon.is_finite() {
        return Vec::new();
    }
    let mut best: Option<&ffi::FfiMapStation> = None;
    let mut best_d = f64::MAX;
    for s in list {
        if !s.latitude.is_finite() || !s.longitude.is_finite() {
            continue;
        }
        let d = crate::domain::haversine_km(lat, lon, s.latitude, s.longitude);
        if d < best_d
            || (d == best_d && best.map(|b| s.id.as_str() < b.id.as_str()).unwrap_or(true))
        {
            best_d = d;
            best = Some(s);
        }
    }
    match best {
        Some(s) => vec![ffi::FfiNearestMapStation {
            id: s.id.clone(),
            name: s.name.clone(),
            water: s.water.clone(),
            distance_km: best_d,
        }],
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

fn is_valid_station_id(id: &str) -> bool {
    client::is_valid_station_id(id)
}

fn migrate_station_selection(
    saved_id: &str,
    recents: &[ffi::FfiRecentStation],
    catalog: &[ffi::FfiStationSummary],
    catalog_loaded: bool,
    catalog_complete: bool,
) -> ffi::FfiMigrationResult {
    let parsed_recents: Vec<RecentStation> = recents.iter().map(Into::into).collect();
    let parsed_catalog: Vec<StationSummary> = catalog.iter().map(Into::into).collect();
    let catalog_ref = if catalog_loaded {
        Some(parsed_catalog.as_slice())
    } else {
        None
    };
    let result = migration::migrate_selection_with_completeness(
        saved_id,
        &parsed_recents,
        catalog_ref,
        catalog_complete,
    );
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
        persisted_recents: result.persisted_recents.iter().map(Into::into).collect(),
        catalog_applied: result.catalog_applied,
    }
}

fn migrate_favorites(
    favorites: &[ffi::FfiRecentStation],
    catalog: &[ffi::FfiStationSummary],
    catalog_loaded: bool,
    catalog_complete: bool,
) -> ffi::FfiFavoriteMigrationResult {
    let parsed_favorites: Vec<RecentStation> = favorites.iter().map(Into::into).collect();
    let parsed_catalog: Vec<StationSummary> = catalog.iter().map(Into::into).collect();
    let catalog_ref = if catalog_loaded {
        Some(parsed_catalog.as_slice())
    } else {
        None
    };
    let result = migration::migrate_favorites_with_completeness(
        &parsed_favorites,
        catalog_ref,
        catalog_complete,
    );
    ffi::FfiFavoriteMigrationResult {
        favorites: result.favorites.iter().map(Into::into).collect(),
        persisted_favorites: result.persisted_favorites.iter().map(Into::into).collect(),
        catalog_applied: result.catalog_applied,
        has_pending_legacy: result.has_pending_legacy,
    }
}

fn resolve_station_metadata(
    id: &str,
    authoritative: &[ffi::FfiRecentStation],
    hints: &[ffi::FfiRecentStation],
) -> Vec<ffi::FfiRecentStation> {
    let authoritative_records: Vec<RecentStation> = authoritative.iter().map(Into::into).collect();
    let hint_records: Vec<RecentStation> = hints.iter().map(Into::into).collect();
    migration::resolve_station_metadata(id, &authoritative_records, &hint_records)
        .map(|item| ffi::FfiRecentStation::from(&item))
        .into_iter()
        .collect()
}

fn resolve_legacy_station_id(
    id: &str,
    catalog: &[ffi::FfiStationSummary],
    catalog_loaded: bool,
) -> Vec<ffi::FfiStationSummary> {
    let parsed_catalog: Vec<StationSummary> = catalog.iter().map(Into::into).collect();
    let catalog_ref = if catalog_loaded {
        Some(parsed_catalog.as_slice())
    } else {
        None
    };
    migration::resolve_legacy_station_id(id, catalog_ref)
        .iter()
        .map(ffi::FfiStationSummary::from)
        .collect()
}

fn merge_quick_access(
    last: &[ffi::FfiRecentStation],
    recents: &[ffi::FfiRecentStation],
    favorites: &[ffi::FfiRecentStation],
    limit: u32,
) -> Vec<ffi::FfiRecentStation> {
    let last_records: Vec<RecentStation> = last.iter().map(Into::into).collect();
    let recent_records: Vec<RecentStation> = recents.iter().map(Into::into).collect();
    let favorite_records: Vec<RecentStation> = favorites.iter().map(Into::into).collect();
    migration::merge_quick_access(
        &last_records,
        &recent_records,
        &favorite_records,
        limit as usize,
    )
    .iter()
    .map(Into::into)
    .collect()
}

fn cover_refresh_due(last_refresh_ms: i64, now_ms: i64, interval_ms: i64) -> bool {
    domain::cover_refresh_due(last_refresh_ms, now_ms, interval_ms)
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
            true,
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
            true,
        );
        assert_eq!(unresolved.state, "unresolved");
        assert!(unresolved.resolved_station.is_empty());

        let stale_pending = migrate_station_selection(
            "00000000-0000-0000-0000-000000000000",
            &recents,
            &catalog,
            true,
            false,
        );
        assert_eq!(stale_pending.state, "pending");
        assert!(!stale_pending.catalog_applied);
        assert_eq!(stale_pending.persisted_recents.len(), 1);
        assert_eq!(stale_pending.persisted_recents[0].id, "rhein-mannheim");
    }

    #[test]
    fn favorite_ffi_helpers_migrate_resolve_and_merge() {
        let legacy = "57090802-C51A-4D09-8340-B4453CD0E1F5";
        let favorites = vec![
            ffi::FfiRecentStation {
                id: legacy.into(),
                name: "OLD".into(),
                water: "RHEIN".into(),
            },
            ffi::FfiRecentStation {
                id: "bonn".into(),
                name: "BONN".into(),
                water: "RHEIN".into(),
            },
        ];
        let catalog = vec![station(
            "rhein-mannheim",
            49.5,
            8.5,
            "57090802-c51a-4d09-8340-b4453cd0e1f5",
        )];

        let pending = migrate_favorites(&favorites, &catalog, false, true);
        assert!(!pending.catalog_applied);
        assert!(pending.has_pending_legacy);
        assert_eq!(pending.favorites.len(), 1);
        assert_eq!(pending.favorites[0].id, "bonn");

        let resolved = migrate_favorites(&favorites, &catalog, true, true);
        assert!(resolved.catalog_applied);
        assert!(!resolved.has_pending_legacy);
        assert_eq!(resolved.favorites.len(), 2);
        assert_eq!(resolved.favorites[0].id, "rhein-mannheim");

        let stale_cache = migrate_favorites(&favorites, &catalog, true, false);
        assert!(!stale_cache.catalog_applied);
        assert!(!stale_cache.has_pending_legacy);
        assert_eq!(stale_cache.favorites.len(), 2);
        assert_eq!(stale_cache.favorites[0].id, "rhein-mannheim");
        assert_eq!(stale_cache.persisted_favorites[0].id, "rhein-mannheim");

        let resolved_id = resolve_legacy_station_id(legacy, &catalog, true);
        assert_eq!(resolved_id.len(), 1);
        assert_eq!(resolved_id[0].id, "rhein-mannheim");
        assert!(resolve_legacy_station_id(legacy, &catalog, false).is_empty());
        assert!(resolve_legacy_station_id("bonn", &catalog, true).is_empty());

        let last = vec![ffi::FfiRecentStation {
            id: "rhein-mannheim".into(),
            name: "LAST".into(),
            water: "RHEIN".into(),
        }];
        let recents = vec![ffi::FfiRecentStation {
            id: "RHEIN-MANNHEIM".into(),
            name: "DUP".into(),
            water: "RHEIN".into(),
        }];
        let merged = merge_quick_access(&last, &recents, &favorites, 3);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].id, "rhein-mannheim");
        assert_eq!(merged[1].id, "bonn");
    }

    #[test]
    fn station_metrics_ffi_exposes_navigation_links_or_empty_sentinels() {
        let with_links = serde_json::json!({
            "station": {
                "id": "rhein-mannheim", "name": "MANNHEIM", "water": "RHEIN",
                "upstream_same_water_station_id": "rhein-speyer",
                "downstream_same_water_station_id": "rhein-worms"
            },
            "water_level": {"station_id": "rhein-mannheim", "unit": "cm",
                "datum": "normalnull",
                "latest": null, "trend": {}, "observations": []}
        });
        let parsed: crate::models::StationSummaryResponse =
            serde_json::from_value(with_links).unwrap();
        let metrics = StationMetrics::from_summary(&parsed, 1).unwrap();
        assert_eq!(
            metrics.upstream_same_water_station_id.as_deref(),
            Some("rhein-speyer")
        );
        let ffi = metrics.into_ffi(false);
        assert_eq!(ffi.upstream_same_water_station_id, "rhein-speyer");
        assert_eq!(ffi.downstream_same_water_station_id, "rhein-worms");
        assert_eq!(ffi.datum, "normalnull");
        assert!(!ffi.from_cache);

        let without_links = serde_json::json!({
            "station": {"id": "rhein-mannheim", "name": "MANNHEIM", "water": "RHEIN"},
            "water_level": {"station_id": "rhein-mannheim", "unit": "cm",
                "latest": null, "trend": {}, "observations": []}
        });
        let parsed: crate::models::StationSummaryResponse =
            serde_json::from_value(without_links).unwrap();
        let ffi = StationMetrics::from_summary(&parsed, 1)
            .unwrap()
            .into_ffi(true);
        assert!(ffi.upstream_same_water_station_id.is_empty());
        assert!(ffi.downstream_same_water_station_id.is_empty());
        assert!(ffi.datum.is_empty());
        assert!(ffi.from_cache);
    }

    #[test]
    fn station_metadata_ffi_keeps_wire_id_for_hints_and_uses_authoritative_spelling() {
        let hints = vec![ffi::FfiRecentStation {
            id: "RHEIN-MANNHEIM".into(),
            name: "OLD".into(),
            water: "RHEIN".into(),
        }];
        let empty: Vec<ffi::FfiRecentStation> = Vec::new();
        let resolved = resolve_station_metadata("rhein-mannheim", &empty, &hints);
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].id, "rhein-mannheim");
        assert_eq!(resolved[0].name, "OLD");

        let authoritative = vec![ffi::FfiRecentStation {
            id: "rhein-speyer".into(),
            name: "SPEYER".into(),
            water: "RHEIN".into(),
        }];
        let resolved = resolve_station_metadata("RHEIN-SPEYER", &authoritative, &hints);
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].id, "rhein-speyer");
        assert_eq!(resolved[0].name, "SPEYER");
        assert!(resolve_station_metadata("rhein-other", &authoritative, &hints).is_empty());
    }

    // Guards late Rust commit calls; the C++ controller also discards stale
    // worker results before calling store_cached_station.
    #[test]
    fn cached_station_commit_rejects_stale_token_and_commits_newer_same_base() {
        let tmp = tempfile::tempdir().unwrap();
        let client = new_client(
            "https://api.example".into(),
            tmp.path().to_string_lossy().into(),
        )
        .unwrap();
        let metrics = |name: &str, fetched: i64| ffi::FfiStationMetrics {
            station_id: "rhein-mannheim".into(),
            station_name: name.into(),
            water: "RHEIN".into(),
            km: 1.0,
            latitude: 1.0,
            longitude: 1.0,
            current_level: 100.0,
            measured_at_ms: 1,
            change_1day: 1.0,
            change_3day: 1.0,
            change_7day: 1.0,
            unit: "cm".into(),
            datum: String::new(),
            history: vec![],
            characteristics: vec![],
            navigation_state: ffi::FfiNavigationState {
                state_mnw_mhw: "normal".into(),
                state_nsw_hsw: "normal".into(),
            },
            upstream_same_water_station_id: String::new(),
            downstream_same_water_station_id: String::new(),
            fetched_at_ms: fetched,
            from_cache: false,
        };

        let newer = metrics("NEWER", 200);
        let stale = metrics("STALE", 100);
        client.store_cached_station(&newer, 2);
        client.store_cached_station(&stale, 1);
        let loaded = client.load_cached_station("rhein-mannheim").unwrap();
        assert_eq!(loaded.station_name, "NEWER");

        let newer_again = metrics("NEWER AGAIN", 300);
        client.store_cached_station(&newer_again, 3);
        let loaded = client.load_cached_station("rhein-mannheim").unwrap();
        assert_eq!(loaded.station_name, "NEWER AGAIN");
    }

    #[test]
    fn cover_refresh_due_ffi_matches_domain_boundaries() {
        let interval = 15 * 60 * 1000;
        assert!(cover_refresh_due(0, 10_000_000, interval));
        assert!(!cover_refresh_due(
            10_000_000 - interval + 1,
            10_000_000,
            interval
        ));
        assert!(cover_refresh_due(
            10_000_000 - interval,
            10_000_000,
            interval
        ));
        assert!(!cover_refresh_due(1, 10_000_000, 0));
    }

    #[test]
    fn station_id_validation_ffi_matches_client_rules() {
        assert!(is_valid_station_id("rhein-mannheim"));
        assert!(is_valid_station_id("57090802-C51A-4D09-8340-B4453CD0E1F5"));
        assert!(!is_valid_station_id(""));
        assert!(!is_valid_station_id("bad/id"));
        assert!(!is_valid_station_id("../admin"));
        assert!(!is_valid_station_id("a b"));
        assert!(!is_valid_station_id(&"a".repeat(129)));
    }

    #[test]
    fn error_helpers_roundtrip() {
        let err = CoreError::RateLimited("slow down".into());
        let text = err.to_string();
        assert_eq!(error_kind(&text), "rate_limited");
        assert_eq!(error_message(&text), "rate limited: slow down");
    }

    fn map_station(id: &str, lat: f64, lon: f64) -> ffi::FfiMapStation {
        ffi::FfiMapStation {
            id: id.into(),
            name: id.to_uppercase(),
            water: "RIVER".into(),
            km: f64::NAN,
            latitude: lat,
            longitude: lon,
            is_active: true,
            is_collectable: true,
            is_stale: false,
            datum: String::new(),
            has_latest: true,
            latest_value: 100.0,
            measured_at_ms: 1,
            unit: "cm".into(),
            change_1day: 1.0,
            change_3day: 2.0,
            change_7day: 3.0,
            has_stats: true,
            stats_min: 90.0,
            stats_max: 110.0,
            stats_start_ms: 1,
            stats_end_ms: 2,
            stats_observation_count: 3,
            trend_status: "stable".into(),
            level_status: "normal".into(),
            range_status: "normal".into(),
            marker_state: "stable".into(),
        }
    }

    #[test]
    fn map_helpers_cover_refresh_freshness_and_neutral_catalog() {
        assert!(map_overview_needs_refresh(0, 1000));
        assert!(!map_overview_needs_refresh(1000, 1000 + 3_600_000));
        assert!(map_overview_needs_refresh(2000, 1000));
        assert_eq!(map_freshness_state(1000, 1000, false), "fresh");
        assert_eq!(map_freshness_state(0, 1000, false), "stale");
        assert_eq!(map_freshness_state(1000, 1000, true), "failed");

        let catalog = vec![station("mapped", 49.5, 8.5, "u1")];
        let neutral = catalog_to_map_stations(&catalog);
        assert_eq!(neutral.len(), 1);
        assert!(!neutral[0].has_latest);
        assert_eq!(neutral[0].marker_state, "unknown");
        assert_eq!(neutral[0].latitude, 49.5);
    }

    #[test]
    fn nearest_map_station_skips_invalid_and_tie_breaks_by_id() {
        let list = vec![
            map_station("missing", f64::NAN, f64::NAN),
            map_station("b", 49.5, 8.5),
            map_station("a", 49.5, 8.5),
            map_station("far", 50.0, 9.0),
        ];
        let nearest = nearest_map_station(&list, 49.49, 8.46);
        assert_eq!(nearest.len(), 1);
        assert_eq!(nearest[0].id, "a");
        assert!(nearest[0].distance_km >= 0.0);
        assert!(nearest_map_station(&[], 49.49, 8.46).is_empty());
        assert!(nearest_map_station(&list, f64::NAN, 8.46).is_empty());
    }

    #[test]
    fn nearest_stations_ffi_and_policy_helpers_work() {
        let list = vec![
            station("far", 50.0, 9.0, "u3"),
            station("missing", f64::NAN, f64::NAN, "u1"),
            station("near", 49.5, 8.5, "u2"),
        ];
        let ranked = nearest_stations(&list, 49.5, 8.5, 2);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].id, "near");
        assert_eq!(ranked[0].latitude, 49.5);
        assert!(ranked[0].distance_km < ranked[1].distance_km);
        assert_eq!(classify_location_fix(1_000, 1_000, 1_000), "fresh");
        assert_eq!(classify_location_fix(0, 1_000, 1_000), "invalid");
        assert!(last_known_hint_allowed(1_000, 2_000));
        assert!(hint_is_newer(2, 1));
    }
}
