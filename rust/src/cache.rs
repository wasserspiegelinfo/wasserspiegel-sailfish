//! File cache for the last station list and per-station dashboard payloads.
//! Written atomically (unique tmp file + rename) so concurrent writers or
//! a killed app never leave half-written JSON behind.
//!
//! Payloads live under a `v2/` subdirectory; legacy Spin cache files at the
//! cache root are ignored and removed best-effort on startup. Nullable
//! in-memory NaN values are serialized as JSON `null` via `Option<f64>`.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::domain::{
    normalize_datum, normalize_navigation_neighbor_id, MapOverview, MapStation, MeasurementPoint,
    StationMetrics, StationSummary, WaterOverview,
};
use crate::error::{CoreError, CoreResult};
use crate::models::{
    deserialize_lenient_optional_string, normalize_navigation_state, null_as_default, ExternalId,
    NavigationState, StationCharacteristicRaw,
};

const CACHE_VERSION_DIR: &str = "v2";
const MAP_OVERVIEW_SCHEMA_VERSION: u32 = 1;
const WATER_OVERVIEW_SCHEMA_VERSION: u32 = 1;
const STATIONS_SCHEMA_VERSION: u32 = 1;
const STATION_METRICS_SCHEMA_VERSION: u32 = 1;

/// Distinguishes simultaneous tmp files from concurrent workers.
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Deserialize)]
struct StationMetricsEnvelope {
    schema_version: u32,
    api_base: String,
    fetched_at_ms: i64,
    payload: SerializableMetrics,
}

#[derive(Serialize, Deserialize)]
struct SerializablePoint {
    timestamp_ms: i64,
    value: f64,
}

fn opt_value(v: f64) -> Option<f64> {
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn from_opt(v: Option<f64>) -> f64 {
    v.unwrap_or(f64::NAN)
}

#[derive(Serialize, Deserialize, Default)]
struct SerializableNavigationState {
    #[serde(default)]
    state_mnw_mhw: Option<String>,
    #[serde(default)]
    state_nsw_hsw: Option<String>,
}

impl From<&NavigationState> for SerializableNavigationState {
    fn from(n: &NavigationState) -> Self {
        SerializableNavigationState {
            state_mnw_mhw: Some(n.state_mnw_mhw.clone()),
            state_nsw_hsw: Some(n.state_nsw_hsw.clone()),
        }
    }
}

impl From<SerializableNavigationState> for NavigationState {
    fn from(n: SerializableNavigationState) -> Self {
        NavigationState {
            state_mnw_mhw: normalize_navigation_state(n.state_mnw_mhw.as_deref()),
            state_nsw_hsw: normalize_navigation_state(n.state_nsw_hsw.as_deref()),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SerializableMetrics {
    station_id: String,
    station_name: String,
    water: String,
    km: Option<f64>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    current_level: Option<f64>,
    measured_at_ms: i64,
    change_1day: Option<f64>,
    change_3day: Option<f64>,
    change_7day: Option<f64>,
    unit: String,
    #[serde(default, deserialize_with = "null_as_default")]
    datum: String,
    history: Vec<SerializablePoint>,
    #[serde(default, deserialize_with = "null_as_default")]
    characteristic_values: Vec<StationCharacteristicRaw>,
    #[serde(default, deserialize_with = "null_as_default")]
    navigation_state: SerializableNavigationState,
    #[serde(default, deserialize_with = "deserialize_lenient_optional_string")]
    upstream_same_water_station_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_lenient_optional_string")]
    downstream_same_water_station_id: Option<String>,
    fetched_at_ms: i64,
}

impl From<&StationMetrics> for SerializableMetrics {
    fn from(m: &StationMetrics) -> Self {
        SerializableMetrics {
            station_id: m.station_id.clone(),
            station_name: m.station_name.clone(),
            water: m.water.clone(),
            km: opt_value(m.km),
            latitude: opt_value(m.latitude),
            longitude: opt_value(m.longitude),
            current_level: opt_value(m.current_level),
            measured_at_ms: m.measured_at_ms,
            change_1day: opt_value(m.change_1day),
            change_3day: opt_value(m.change_3day),
            change_7day: opt_value(m.change_7day),
            unit: m.unit.clone(),
            datum: m.datum.clone(),
            history: m
                .history
                .iter()
                .map(|p| SerializablePoint {
                    timestamp_ms: p.timestamp_ms,
                    value: p.value,
                })
                .collect(),
            characteristic_values: m
                .characteristics
                .iter()
                .map(StationCharacteristicRaw::from)
                .collect(),
            navigation_state: SerializableNavigationState::from(&m.navigation_state),
            upstream_same_water_station_id: m.upstream_same_water_station_id.clone(),
            downstream_same_water_station_id: m.downstream_same_water_station_id.clone(),
            fetched_at_ms: m.fetched_at_ms,
        }
    }
}

impl From<SerializableMetrics> for StationMetrics {
    fn from(s: SerializableMetrics) -> Self {
        let upstream_same_water_station_id = normalize_navigation_neighbor_id(
            s.upstream_same_water_station_id.as_deref(),
            &s.station_id,
        );
        let downstream_same_water_station_id = normalize_navigation_neighbor_id(
            s.downstream_same_water_station_id.as_deref(),
            &s.station_id,
        );
        StationMetrics {
            station_id: s.station_id,
            station_name: s.station_name,
            water: s.water,
            km: from_opt(s.km),
            latitude: from_opt(s.latitude),
            longitude: from_opt(s.longitude),
            current_level: from_opt(s.current_level),
            measured_at_ms: s.measured_at_ms,
            change_1day: from_opt(s.change_1day),
            change_3day: from_opt(s.change_3day),
            change_7day: from_opt(s.change_7day),
            unit: s.unit,
            datum: normalize_datum(Some(s.datum.as_str())),
            history: s
                .history
                .into_iter()
                .map(|p| MeasurementPoint {
                    timestamp_ms: p.timestamp_ms,
                    value: p.value,
                })
                .collect(),
            characteristics: s
                .characteristic_values
                .into_iter()
                .filter_map(StationCharacteristicRaw::into_domain)
                .collect(),
            navigation_state: s.navigation_state.into(),
            upstream_same_water_station_id,
            downstream_same_water_station_id,
            fetched_at_ms: s.fetched_at_ms,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SerializableSummary {
    id: String,
    name: String,
    water: String,
    km: Option<f64>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    #[serde(default)]
    external_ids: Vec<ExternalId>,
}

#[derive(Serialize, Deserialize)]
struct SerializableMapStation {
    id: String,
    name: String,
    water: String,
    km: Option<f64>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    is_active: bool,
    is_collectable: bool,
    is_stale: bool,
    #[serde(default)]
    datum: String,
    has_latest: bool,
    latest_value: Option<f64>,
    measured_at_ms: i64,
    unit: String,
    change_1day: Option<f64>,
    change_3day: Option<f64>,
    change_7day: Option<f64>,
    has_stats: bool,
    stats_min: Option<f64>,
    stats_max: Option<f64>,
    stats_start_ms: i64,
    stats_end_ms: i64,
    stats_observation_count: i64,
    trend_status: String,
    level_status: String,
    range_status: String,
    marker_state: String,
}

impl From<&MapStation> for SerializableMapStation {
    fn from(s: &MapStation) -> Self {
        SerializableMapStation {
            id: s.id.clone(),
            name: s.name.clone(),
            water: s.water.clone(),
            km: opt_value(s.km),
            latitude: opt_value(s.latitude),
            longitude: opt_value(s.longitude),
            is_active: s.is_active,
            is_collectable: s.is_collectable,
            is_stale: s.is_stale,
            datum: s.datum.clone(),
            has_latest: s.has_latest,
            latest_value: opt_value(s.latest_value),
            measured_at_ms: s.measured_at_ms,
            unit: s.unit.clone(),
            change_1day: opt_value(s.change_1day),
            change_3day: opt_value(s.change_3day),
            change_7day: opt_value(s.change_7day),
            has_stats: s.has_stats,
            stats_min: opt_value(s.stats_min),
            stats_max: opt_value(s.stats_max),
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

impl From<SerializableMapStation> for MapStation {
    fn from(s: SerializableMapStation) -> Self {
        MapStation {
            id: s.id,
            name: s.name,
            water: s.water,
            km: from_opt(s.km),
            latitude: from_opt(s.latitude),
            longitude: from_opt(s.longitude),
            is_active: s.is_active,
            is_collectable: s.is_collectable,
            is_stale: s.is_stale,
            datum: s.datum,
            has_latest: s.has_latest,
            latest_value: from_opt(s.latest_value),
            measured_at_ms: s.measured_at_ms,
            unit: s.unit,
            change_1day: from_opt(s.change_1day),
            change_3day: from_opt(s.change_3day),
            change_7day: from_opt(s.change_7day),
            has_stats: s.has_stats,
            stats_min: from_opt(s.stats_min),
            stats_max: from_opt(s.stats_max),
            stats_start_ms: s.stats_start_ms,
            stats_end_ms: s.stats_end_ms,
            stats_observation_count: s.stats_observation_count,
            trend_status: s.trend_status,
            level_status: s.level_status,
            range_status: s.range_status,
            marker_state: s.marker_state,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SerializableMapOverview {
    generated_at_ms: i64,
    period: String,
    unit: String,
    stations: Vec<SerializableMapStation>,
}

#[derive(Serialize, Deserialize)]
struct MapOverviewEnvelope {
    schema_version: u32,
    api_base: String,
    fetched_at_ms: i64,
    payload: SerializableMapOverview,
}

#[derive(Serialize, Deserialize)]
struct SerializableWaterOverview {
    water: String,
    generated_at_ms: i64,
    period: String,
    unit: String,
    stations: Vec<SerializableMapStation>,
}

#[derive(Serialize, Deserialize)]
struct WaterOverviewEnvelope {
    schema_version: u32,
    api_base: String,
    requested_water: String,
    fetched_at_ms: i64,
    payload: SerializableWaterOverview,
}

fn stable_hash_hex(input: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn water_overview_filename(api_base: &str, requested_water: &str) -> String {
    let key = format!("{api_base}\n{}", requested_water.trim());
    format!("water_overview_{}.json", stable_hash_hex(&key))
}

#[derive(Serialize, Deserialize)]
struct StationsEnvelope {
    schema_version: u32,
    api_base: String,
    fetched_at_ms: i64,
    payload: Vec<SerializableSummary>,
}

#[derive(Default)]
pub struct Cache {
    dir: Option<PathBuf>,
}

impl Cache {
    pub fn set_dir(&mut self, dir: String) {
        let path = PathBuf::from(dir);
        cleanup_legacy_files(&path);
        self.dir = Some(path);
    }

    // ---- stations list ----

    pub fn store_stations(&self, stations: &[StationSummary], api_base: &str) -> CoreResult<i64> {
        if stations.is_empty() {
            return Err(CoreError::IncompleteCatalog(
                "refusing to cache an empty station catalog".into(),
            ));
        }
        let now = chrono::Utc::now().timestamp_millis();
        let env = StationsEnvelope {
            schema_version: STATIONS_SCHEMA_VERSION,
            api_base: api_base.to_string(),
            fetched_at_ms: now,
            payload: stations
                .iter()
                .map(|s| SerializableSummary {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    water: s.water.clone(),
                    km: opt_value(s.km),
                    latitude: opt_value(s.latitude),
                    longitude: opt_value(s.longitude),
                    external_ids: s.external_ids.clone(),
                })
                .collect::<Vec<_>>(),
        };
        self.write_json("stations.json", &env)?;
        Ok(now)
    }

    pub fn load_stations(&self, api_base: &str) -> CoreResult<(Vec<StationSummary>, i64)> {
        let env: StationsEnvelope = self.read_json("stations.json")?;
        if env.schema_version != STATIONS_SCHEMA_VERSION {
            return Err(CoreError::Cache(format!(
                "unsupported station cache schema {}",
                env.schema_version
            )));
        }
        if env.api_base != api_base {
            return Err(CoreError::NotFound(
                "no cached station list for configured API base".into(),
            ));
        }
        Ok((
            env.payload
                .into_iter()
                .map(|s| StationSummary {
                    id: s.id,
                    name: s.name,
                    water: s.water,
                    km: from_opt(s.km),
                    latitude: from_opt(s.latitude),
                    longitude: from_opt(s.longitude),
                    external_ids: s.external_ids,
                })
                .collect(),
            env.fetched_at_ms,
        ))
    }

    // ---- station metrics ----

    pub fn store_station_metrics(
        &self,
        metrics: &StationMetrics,
        api_base: &str,
    ) -> CoreResult<()> {
        let env = StationMetricsEnvelope {
            schema_version: STATION_METRICS_SCHEMA_VERSION,
            api_base: api_base.to_string(),
            fetched_at_ms: metrics.fetched_at_ms,
            payload: SerializableMetrics::from(metrics),
        };
        let fname = format!("station_{}.json", sanitize_id(&metrics.station_id));
        self.write_json(&fname, &env)
    }

    pub fn load_station_metrics(
        &self,
        station_id: &str,
        api_base: &str,
    ) -> CoreResult<(StationMetrics, i64)> {
        let fname = format!("station_{}.json", sanitize_id(station_id));
        let path = self.path_for(&fname)?;
        let data = fs::read(&path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => CoreError::NotFound(format!("no cached {fname}")),
            _ => CoreError::Cache(format!("failed to read {fname}: {e}")),
        })?;
        // Unscoped pre-gauge station caches are ignored (a cache miss) so
        // another server's summary cannot be shown after a base swap.
        let value: serde_json::Value = serde_json::from_slice(&data)
            .map_err(|e| CoreError::Cache(format!("corrupt cache {fname}: {e}")))?;
        if value.get("api_base").is_none() {
            return Err(CoreError::NotFound(format!("no scoped cached {fname}")));
        }
        let env: StationMetricsEnvelope = serde_json::from_value(value)
            .map_err(|e| CoreError::Cache(format!("corrupt cache {fname}: {e}")))?;
        if env.schema_version != STATION_METRICS_SCHEMA_VERSION {
            return Err(CoreError::Cache(format!(
                "unsupported station cache schema {}",
                env.schema_version
            )));
        }
        if env.api_base != api_base {
            return Err(CoreError::NotFound(
                "no cached station summary for configured API base".into(),
            ));
        }
        let metrics = StationMetrics::from(env.payload);
        Ok((metrics.clone(), metrics.fetched_at_ms))
    }

    // ---- map overview ----

    pub fn store_map_overview(&self, overview: &MapOverview, api_base: &str) -> CoreResult<()> {
        let env = MapOverviewEnvelope {
            schema_version: MAP_OVERVIEW_SCHEMA_VERSION,
            api_base: api_base.to_string(),
            fetched_at_ms: overview.fetched_at_ms,
            payload: SerializableMapOverview {
                generated_at_ms: overview.generated_at_ms,
                period: overview.period.clone(),
                unit: overview.unit.clone(),
                stations: overview
                    .stations
                    .iter()
                    .map(SerializableMapStation::from)
                    .collect(),
            },
        };
        self.write_json("map_overview.json", &env)
    }

    pub fn load_map_overview(&self, api_base: &str) -> CoreResult<MapOverview> {
        let env: MapOverviewEnvelope = self.read_json("map_overview.json")?;
        if env.schema_version != MAP_OVERVIEW_SCHEMA_VERSION {
            return Err(CoreError::Cache(format!(
                "unsupported map overview cache schema {}",
                env.schema_version
            )));
        }
        if env.api_base != api_base {
            return Err(CoreError::NotFound(
                "no cached map overview for configured API base".into(),
            ));
        }
        Ok(MapOverview {
            generated_at_ms: env.payload.generated_at_ms,
            fetched_at_ms: env.fetched_at_ms,
            period: env.payload.period,
            unit: env.payload.unit,
            stations: env
                .payload
                .stations
                .into_iter()
                .map(MapStation::from)
                .collect(),
        })
    }

    // ---- water overview ----

    pub fn store_water_overview(
        &self,
        requested_water: &str,
        overview: &WaterOverview,
        api_base: &str,
    ) -> CoreResult<()> {
        let key = requested_water.trim();
        overview.validate_contract(key)?;
        let env = WaterOverviewEnvelope {
            schema_version: WATER_OVERVIEW_SCHEMA_VERSION,
            api_base: api_base.to_string(),
            requested_water: key.to_string(),
            fetched_at_ms: overview.fetched_at_ms,
            payload: SerializableWaterOverview {
                water: overview.water.clone(),
                generated_at_ms: overview.generated_at_ms,
                period: overview.period.clone(),
                unit: overview.unit.clone(),
                stations: overview
                    .stations
                    .iter()
                    .filter(|station| crate::domain::is_river_view_station(station))
                    .map(SerializableMapStation::from)
                    .collect(),
            },
        };
        let fname = water_overview_filename(api_base, key);
        self.write_json(&fname, &env)
    }

    pub fn load_water_overview(
        &self,
        requested_water: &str,
        api_base: &str,
    ) -> CoreResult<WaterOverview> {
        let key = requested_water.trim();
        if key.is_empty() || key == "." || key == ".." {
            return Err(CoreError::InvalidRequest("water name is invalid".into()));
        }
        let fname = water_overview_filename(api_base, key);
        let env: WaterOverviewEnvelope = self.read_json(&fname)?;
        if env.schema_version != WATER_OVERVIEW_SCHEMA_VERSION {
            return Err(CoreError::Cache(format!(
                "unsupported water overview cache schema {}",
                env.schema_version
            )));
        }
        if env.api_base != api_base || env.requested_water != key {
            return Err(CoreError::NotFound(
                "no cached water overview for configured API base/request".into(),
            ));
        }
        let mut overview = WaterOverview {
            water: env.payload.water,
            generated_at_ms: env.payload.generated_at_ms,
            fetched_at_ms: env.fetched_at_ms,
            period: env.payload.period,
            unit: env.payload.unit,
            stations: env
                .payload
                .stations
                .into_iter()
                .map(MapStation::from)
                .collect(),
        };
        overview.validate_contract(key).map_err(|e| {
            CoreError::Cache(format!("corrupt water overview cache: {}", e.message()))
        })?;
        overview.retain_river_view_stations();
        Ok(overview)
    }

    // ---- helpers ----

    fn path_for(&self, name: &str) -> CoreResult<PathBuf> {
        let dir = self
            .dir
            .as_deref()
            .ok_or_else(|| CoreError::Cache("cache directory not configured".into()))?;
        Ok(dir.join(CACHE_VERSION_DIR).join(name))
    }

    fn write_json<T: Serialize>(&self, name: &str, value: &T) -> CoreResult<()> {
        let path = self.path_for(name)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| CoreError::Cache(format!("create dir for {name}: {e}")))?;
        }
        let tmp = path.with_extension(format!(
            "tmp.{}.{}",
            std::process::id(),
            TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        if let Err(e) = (|| {
            let data = serde_json::to_vec(value)?;
            fs::write(&tmp, data).map_err(|e| CoreError::Cache(e.to_string()))?;
            fs::rename(&tmp, &path).map_err(|e| CoreError::Cache(e.to_string()))
        })() {
            let _ = fs::remove_file(&tmp);
            return Err(CoreError::Cache(format!("failed to store {name}: {e}")));
        }
        Ok(())
    }

    fn read_json<T: for<'de> Deserialize<'de>>(&self, name: &str) -> CoreResult<T> {
        let path = self.path_for(name)?;
        let data = fs::read(&path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => CoreError::NotFound(format!("no cached {name}")),
            _ => CoreError::Cache(format!("failed to read {name}: {e}")),
        })?;
        serde_json::from_slice(&data)
            .map_err(|e| CoreError::Cache(format!("corrupt cache {name}: {e}")))
    }
}

/// Best-effort removal of legacy Spin cache files from the cache root.
fn cleanup_legacy_files(dir: &std::path::Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name == "stations.json" || (name.starts_with("station_") && name.ends_with(".json")) {
            let _ = fs::remove_file(path);
        }
    }
}

fn sanitize_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::StationCharacteristic;

    fn sample_metrics() -> StationMetrics {
        StationMetrics {
            station_id: "rhein-mannheim".into(),
            station_name: "MANNHEIM".into(),
            water: "RHEIN".into(),
            km: 424.7,
            latitude: 49.4,
            longitude: 8.4,
            current_level: 71.0,
            measured_at_ms: 1_755_000_000_000,
            change_1day: -3.0,
            change_3day: 3.5,
            change_7day: 16.0,
            unit: "cm".into(),
            datum: "normalnull".into(),
            history: vec![
                MeasurementPoint {
                    timestamp_ms: 1,
                    value: 80.0,
                },
                MeasurementPoint {
                    timestamp_ms: 2,
                    value: 75.5,
                },
            ],
            characteristics: vec![
                StationCharacteristic {
                    shortname: "MNW".into(),
                    longname: "Mittel der Niedrigwasserstände".into(),
                    unit: "cm".into(),
                    value: 132.0,
                    occurrences: vec![],
                    timespan_start: Some("2010-11-01".into()),
                    timespan_end: Some("2020-10-31".into()),
                    valid_from: None,
                },
                StationCharacteristic {
                    shortname: "HHW".into(),
                    longname: "Höchster Hochwasserstand".into(),
                    unit: "cm".into(),
                    value: 917.0,
                    occurrences: vec!["1882-12-29".into()],
                    timespan_start: None,
                    timespan_end: None,
                    valid_from: None,
                },
            ],
            navigation_state: NavigationState {
                state_mnw_mhw: "normal".into(),
                state_nsw_hsw: "high".into(),
            },
            upstream_same_water_station_id: Some("rhein-speyer".into()),
            downstream_same_water_station_id: Some("rhein-worms".into()),
            fetched_at_ms: 1_755_000_600_000,
        }
    }

    const BASE: &str = "https://api.example";

    fn temp_cache(dir: &std::path::Path) -> Cache {
        let mut c = Cache::default();
        c.set_dir(dir.to_string_lossy().into());
        c
    }

    #[test]
    fn roundtrip_metrics_and_stations() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());

        let m = sample_metrics();
        cache.store_station_metrics(&m, BASE).unwrap();
        let (loaded, fetched_at) = cache.load_station_metrics(&m.station_id, BASE).unwrap();
        assert_eq!(loaded.station_name, "MANNHEIM");
        assert_eq!(loaded.history.len(), 2);
        assert_eq!(loaded.history[1].value, 75.5);
        assert_eq!(loaded.measured_at_ms, m.measured_at_ms);
        assert_eq!(fetched_at, m.fetched_at_ms);
        assert_eq!(loaded.datum, "normalnull");
        assert_eq!(loaded.characteristics.len(), 2);
        assert_eq!(loaded.characteristics[0].shortname, "MNW");
        assert_eq!(loaded.characteristics[0].value, 132.0);
        assert_eq!(
            loaded.characteristics[0].timespan_start.as_deref(),
            Some("2010-11-01")
        );
        assert_eq!(loaded.characteristics[1].shortname, "HHW");
        assert_eq!(loaded.characteristics[1].occurrences, vec!["1882-12-29"]);
        assert_eq!(loaded.navigation_state.state_mnw_mhw, "normal");
        assert_eq!(loaded.navigation_state.state_nsw_hsw, "high");
        assert_eq!(
            loaded.upstream_same_water_station_id.as_deref(),
            Some("rhein-speyer")
        );
        assert_eq!(
            loaded.downstream_same_water_station_id.as_deref(),
            Some("rhein-worms")
        );

        let stations = vec![StationSummary {
            id: "rhein-bonn".into(),
            name: "BONN".into(),
            water: "RHEIN".into(),
            km: 654.3,
            latitude: 1.0,
            longitude: 2.0,
            external_ids: vec![ExternalId {
                name: "pegelonline".into(),
                id: "uuid-bonn".into(),
            }],
        }];
        cache.store_stations(&stations, BASE).unwrap();
        let (loaded, _) = cache.load_stations(BASE).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "BONN");
        assert_eq!(loaded[0].external_ids[0].id, "uuid-bonn");
    }

    #[test]
    fn roundtrip_nan_in_every_nullable_field() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        let m = StationMetrics {
            station_id: "x".into(),
            station_name: "X".into(),
            water: "Y".into(),
            km: f64::NAN,
            latitude: f64::NAN,
            longitude: f64::NAN,
            current_level: f64::NAN,
            measured_at_ms: 0,
            change_1day: f64::NAN,
            change_3day: f64::NAN,
            change_7day: f64::NAN,
            unit: "cm".into(),
            datum: String::new(),
            history: vec![],
            characteristics: vec![],
            navigation_state: NavigationState::default(),
            upstream_same_water_station_id: None,
            downstream_same_water_station_id: None,
            fetched_at_ms: 1,
        };
        cache.store_station_metrics(&m, BASE).unwrap();
        let (loaded, _) = cache.load_station_metrics("x", BASE).unwrap();
        assert!(loaded.km.is_nan());
        assert!(loaded.latitude.is_nan());
        assert!(loaded.longitude.is_nan());
        assert!(loaded.current_level.is_nan());
        assert!(loaded.change_1day.is_nan());
        assert!(loaded.change_3day.is_nan());
        assert!(loaded.change_7day.is_nan());

        let stations = vec![StationSummary {
            id: "x".into(),
            name: "X".into(),
            water: "Y".into(),
            km: f64::NAN,
            latitude: f64::NAN,
            longitude: f64::NAN,
            external_ids: vec![],
        }];
        cache.store_stations(&stations, BASE).unwrap();
        let (loaded, _) = cache.load_stations(BASE).unwrap();
        assert!(loaded[0].km.is_nan());
        assert!(loaded[0].latitude.is_nan());
        assert!(loaded[0].longitude.is_nan());
    }

    #[test]
    fn cached_null_datum_loads_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(CACHE_VERSION_DIR);
        fs::create_dir_all(&dir).unwrap();
        let payload = serde_json::json!({
            "schema_version": 1,
            "api_base": BASE,
            "fetched_at_ms": 123,
            "payload": {
                "station_id": "x", "station_name": "X", "water": "Y",
                "km": null, "latitude": null, "longitude": null,
                "current_level": 12.0, "measured_at_ms": 100,
                "change_1day": null, "change_3day": null, "change_7day": null,
                "unit": "cm", "datum": null, "history": [], "fetched_at_ms": 123
            }
        });
        fs::write(dir.join("station_x.json"), payload.to_string()).unwrap();
        let cache = temp_cache(tmp.path());
        let (loaded, _) = cache.load_station_metrics("x", BASE).unwrap();
        assert_eq!(loaded.datum, "");
    }

    #[test]
    fn legacy_cached_metrics_without_gauge_fields_load_empty_unknown() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(CACHE_VERSION_DIR);
        fs::create_dir_all(&dir).unwrap();
        let legacy = serde_json::json!({
            "schema_version": 1,
            "api_base": BASE,
            "fetched_at_ms": 123,
            "payload": {
                "station_id": "x", "station_name": "X", "water": "Y",
                "km": null, "latitude": null, "longitude": null,
                "current_level": 12.0, "measured_at_ms": 100,
                "change_1day": null, "change_3day": null, "change_7day": null,
                "unit": "cm", "history": [], "fetched_at_ms": 123
            }
        });
        fs::write(dir.join("station_x.json"), legacy.to_string()).unwrap();
        let cache = temp_cache(tmp.path());
        let (loaded, _) = cache.load_station_metrics("x", BASE).unwrap();
        assert_eq!(loaded.current_level, 12.0);
        assert_eq!(loaded.datum, "");
        assert!(loaded.characteristics.is_empty());
        assert_eq!(loaded.navigation_state, NavigationState::default());
        assert!(loaded.upstream_same_water_station_id.is_none());
        assert!(loaded.downstream_same_water_station_id.is_none());
    }

    #[test]
    fn cached_navigation_links_share_validation_and_survive_sibling_bad_value() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(CACHE_VERSION_DIR);
        fs::create_dir_all(&dir).unwrap();
        let mixed = serde_json::json!({
            "schema_version": 1,
            "api_base": BASE,
            "fetched_at_ms": 123,
            "payload": {
                "station_id": "rhein-mannheim", "station_name": "MANNHEIM", "water": "RHEIN",
                "km": 1.0, "latitude": 1.0, "longitude": 1.0,
                "current_level": 12.0, "measured_at_ms": 100,
                "change_1day": null, "change_3day": null, "change_7day": null,
                "unit": "cm", "history": [],
                "upstream_same_water_station_id": ["bad-shape"],
                "downstream_same_water_station_id": "rhein-worms",
                "fetched_at_ms": 123
            }
        });
        fs::write(dir.join("station_rhein-mannheim.json"), mixed.to_string()).unwrap();
        let cache = temp_cache(tmp.path());
        let (loaded, _) = cache.load_station_metrics("rhein-mannheim", BASE).unwrap();
        assert!(loaded.upstream_same_water_station_id.is_none());
        assert_eq!(
            loaded.downstream_same_water_station_id.as_deref(),
            Some("rhein-worms")
        );

        let invalid = serde_json::json!({
            "schema_version": 1,
            "api_base": BASE,
            "fetched_at_ms": 123,
            "payload": {
                "station_id": "rhein-mannheim", "station_name": "MANNHEIM", "water": "RHEIN",
                "km": null, "latitude": null, "longitude": null,
                "current_level": null, "measured_at_ms": 0,
                "change_1day": null, "change_3day": null, "change_7day": null,
                "unit": "cm", "history": [],
                "upstream_same_water_station_id": "RHEIN-MANNHEIM",
                "downstream_same_water_station_id": "57090802-C51A-4D09-8340-B4453CD0E1F5",
                "fetched_at_ms": 123
            }
        });
        fs::write(dir.join("station_rhein-mannheim.json"), invalid.to_string()).unwrap();
        let (loaded, _) = cache.load_station_metrics("rhein-mannheim", BASE).unwrap();
        assert!(loaded.upstream_same_water_station_id.is_none());
        assert!(loaded.downstream_same_water_station_id.is_none());
    }

    #[test]
    fn unscoped_legacy_station_cache_is_ignored_and_cache_is_base_scoped() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(CACHE_VERSION_DIR);
        fs::create_dir_all(&dir).unwrap();
        let unscoped = serde_json::json!({
            "fetched_at_ms": 123,
            "payload": {
                "station_id": "x", "station_name": "X", "water": "Y",
                "km": null, "latitude": null, "longitude": null,
                "current_level": 12.0, "measured_at_ms": 100,
                "change_1day": null, "change_3day": null, "change_7day": null,
                "unit": "cm", "history": [], "fetched_at_ms": 123
            }
        });
        fs::write(dir.join("station_x.json"), unscoped.to_string()).unwrap();
        let cache = temp_cache(tmp.path());
        assert!(matches!(
            cache.load_station_metrics("x", BASE),
            Err(CoreError::NotFound(_))
        ));

        let m = sample_metrics();
        cache
            .store_station_metrics(&m, "https://a.example")
            .unwrap();
        assert!(matches!(
            cache.load_station_metrics(&m.station_id, "https://b.example"),
            Err(CoreError::NotFound(_))
        ));
        let (loaded, _) = cache
            .load_station_metrics(&m.station_id, "https://a.example")
            .unwrap();
        assert_eq!(loaded.station_id, m.station_id);
    }

    #[test]
    fn null_or_unknown_cached_gauge_fields_load_safely() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(CACHE_VERSION_DIR);
        fs::create_dir_all(&dir).unwrap();
        let null_fields = serde_json::json!({
            "schema_version": 1,
            "api_base": BASE,
            "fetched_at_ms": 123,
            "payload": {
                "station_id": "x", "station_name": "X", "water": "Y",
                "km": null, "latitude": null, "longitude": null,
                "current_level": 12.0, "measured_at_ms": 100,
                "change_1day": null, "change_3day": null, "change_7day": null,
                "unit": "cm", "history": [],
                "characteristic_values": null,
                "navigation_state": null,
                "fetched_at_ms": 123
            }
        });
        fs::write(dir.join("station_x.json"), null_fields.to_string()).unwrap();
        let cache = temp_cache(tmp.path());
        let (loaded, _) = cache.load_station_metrics("x", BASE).unwrap();
        assert!(loaded.characteristics.is_empty());
        assert_eq!(loaded.navigation_state, NavigationState::default());

        let unknown = serde_json::json!({
            "schema_version": 1,
            "api_base": BASE,
            "fetched_at_ms": 123,
            "payload": {
                "station_id": "y", "station_name": "Y", "water": "R",
                "km": null, "latitude": null, "longitude": null,
                "current_level": 12.0, "measured_at_ms": 100,
                "change_1day": null, "change_3day": null, "change_7day": null,
                "unit": "cm", "history": [],
                "characteristic_values": [
                    {"shortname": "MNW", "longname": "MNW", "unit": "cm", "value": 100.0},
                    {"shortname": "NULLVAL", "longname": "bad", "unit": "cm", "value": null},
                    {"shortname": "", "longname": "bad", "unit": "cm", "value": 1.0}
                ],
                "navigation_state": {"state_mnw_mhw": "bogus", "state_nsw_hsw": "high"},
                "fetched_at_ms": 123
            }
        });
        fs::write(dir.join("station_y.json"), unknown.to_string()).unwrap();
        let (loaded, _) = cache.load_station_metrics("y", BASE).unwrap();
        assert_eq!(loaded.characteristics.len(), 1);
        assert_eq!(loaded.characteristics[0].shortname, "MNW");
        assert_eq!(loaded.navigation_state.state_mnw_mhw, "unknown");
        assert_eq!(loaded.navigation_state.state_nsw_hsw, "high");
    }

    #[test]
    fn legacy_cache_files_are_removed_and_ignored() {
        let tmp = tempfile::tempdir().unwrap();
        let legacy_stations = tmp.path().join("stations.json");
        let legacy_metrics = tmp.path().join("station_old.json");
        fs::write(&legacy_stations, "legacy").unwrap();
        fs::write(&legacy_metrics, "legacy").unwrap();

        let cache = temp_cache(tmp.path());
        assert!(!legacy_stations.exists());
        assert!(!legacy_metrics.exists());
        assert!(matches!(
            cache.load_stations(BASE),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn empty_station_catalog_does_not_replace_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        let stations = vec![StationSummary {
            id: "rhein-bonn".into(),
            name: "BONN".into(),
            water: "RHEIN".into(),
            km: 654.3,
            latitude: 1.0,
            longitude: 2.0,
            external_ids: vec![],
        }];
        let stored_at = cache.store_stations(&stations, BASE).unwrap();
        let err = cache.store_stations(&[], BASE).unwrap_err();
        assert!(matches!(err, CoreError::IncompleteCatalog(_)));
        let (loaded, fetched_at) = cache.load_stations(BASE).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "rhein-bonn");
        assert_eq!(fetched_at, stored_at);
    }

    #[test]
    fn station_cache_is_scoped_to_api_base() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        let station = |id: &str| StationSummary {
            id: id.into(),
            name: id.to_uppercase(),
            water: "RIVER".into(),
            km: f64::NAN,
            latitude: f64::NAN,
            longitude: f64::NAN,
            external_ids: vec![],
        };
        cache
            .store_stations(&[station("from-a")], "https://a.example")
            .unwrap();
        assert!(matches!(
            cache.load_stations("https://b.example"),
            Err(CoreError::NotFound(_))
        ));
        let (loaded, _) = cache.load_stations("https://a.example").unwrap();
        assert_eq!(loaded[0].id, "from-a");
        cache
            .store_stations(&[station("from-b")], "https://b.example")
            .unwrap();
        let (loaded, _) = cache.load_stations("https://b.example").unwrap();
        assert_eq!(loaded[0].id, "from-b");
        assert!(matches!(
            cache.load_stations("https://a.example"),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn corrupt_v2_cache_is_recoverable() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        fs::create_dir_all(tmp.path().join(CACHE_VERSION_DIR)).unwrap();
        fs::write(
            tmp.path().join(CACHE_VERSION_DIR).join("stations.json"),
            "{not json",
        )
        .unwrap();
        assert!(matches!(
            cache.load_stations(BASE),
            Err(CoreError::Cache(_))
        ));
    }

    #[test]
    fn missing_cache_is_not_found() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        assert!(matches!(
            cache.load_station_metrics("nope", BASE),
            Err(CoreError::NotFound(_))
        ));
    }

    fn sample_overview() -> MapOverview {
        MapOverview {
            generated_at_ms: 1_755_000_000_000,
            fetched_at_ms: 1_755_000_600_000,
            period: "P90D".into(),
            unit: "cm".into(),
            stations: vec![
                MapStation {
                    id: "full".into(),
                    name: "FULL".into(),
                    water: "RHEIN".into(),
                    km: 10.0,
                    latitude: 49.5,
                    longitude: 8.5,
                    is_active: true,
                    is_collectable: true,
                    is_stale: false,
                    datum: "normalnull".into(),
                    has_latest: true,
                    latest_value: 200.0,
                    measured_at_ms: 1_755_000_000_000,
                    unit: "cm".into(),
                    change_1day: 6.0,
                    change_3day: 2.0,
                    change_7day: -1.0,
                    has_stats: true,
                    stats_min: 100.0,
                    stats_max: 300.0,
                    stats_start_ms: 1,
                    stats_end_ms: 2,
                    stats_observation_count: 10,
                    trend_status: "rising".into(),
                    level_status: "near_low".into(),
                    range_status: "near_high".into(),
                    marker_state: "rising".into(),
                },
                MapStation {
                    id: "missing".into(),
                    name: "MISSING".into(),
                    water: "ELBE".into(),
                    km: f64::NAN,
                    latitude: f64::NAN,
                    longitude: f64::NAN,
                    is_active: true,
                    is_collectable: false,
                    is_stale: true,
                    datum: String::new(),
                    has_latest: false,
                    latest_value: f64::NAN,
                    measured_at_ms: 0,
                    unit: "cm".into(),
                    change_1day: f64::NAN,
                    change_3day: f64::NAN,
                    change_7day: 1.5,
                    has_stats: false,
                    stats_min: f64::NAN,
                    stats_max: f64::NAN,
                    stats_start_ms: 0,
                    stats_end_ms: 0,
                    stats_observation_count: 0,
                    trend_status: "unknown".into(),
                    level_status: "unknown".into(),
                    range_status: "unknown".into(),
                    marker_state: "unknown".into(),
                },
            ],
        }
    }

    #[test]
    fn map_overview_roundtrips_nullable_fields_and_metadata() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        let overview = sample_overview();
        cache
            .store_map_overview(&overview, "https://api.example")
            .unwrap();
        let loaded = cache.load_map_overview("https://api.example").unwrap();
        assert_eq!(loaded.generated_at_ms, overview.generated_at_ms);
        assert_eq!(loaded.fetched_at_ms, overview.fetched_at_ms);
        assert_eq!(loaded.period, "P90D");
        assert_eq!(loaded.unit, "cm");
        assert_eq!(loaded.stations.len(), 2);
        let full = &loaded.stations[0];
        assert_eq!(full.datum, "normalnull");
        assert!(full.has_latest);
        assert!(full.has_stats);
        assert_eq!(full.stats_observation_count, 10);
        let missing = &loaded.stations[1];
        assert!(missing.km.is_nan());
        assert!(missing.latitude.is_nan());
        assert!(missing.longitude.is_nan());
        assert!(missing.latest_value.is_nan());
        assert!(!missing.has_latest);
        assert!(!missing.has_stats);
        assert!(missing.change_1day.is_nan());
        assert!(missing.change_3day.is_nan());
        assert_eq!(missing.change_7day, 1.5);
        assert!(missing.stats_min.is_nan());
        assert!(missing.stats_max.is_nan());
        assert_eq!(missing.marker_state, "unknown");
    }

    #[test]
    fn map_overview_cache_rejects_other_base_schema_and_corrupt() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        cache
            .store_map_overview(&sample_overview(), "https://api.example")
            .unwrap();
        assert!(matches!(
            cache.load_map_overview("https://other.example"),
            Err(CoreError::NotFound(_))
        ));

        let path = tmp.path().join(CACHE_VERSION_DIR).join("map_overview.json");
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        value["schema_version"] = serde_json::json!(999);
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(matches!(
            cache.load_map_overview("https://api.example"),
            Err(CoreError::Cache(_))
        ));

        fs::write(&path, "{not json").unwrap();
        assert!(matches!(
            cache.load_map_overview("https://api.example"),
            Err(CoreError::Cache(_))
        ));
    }

    fn sample_water_overview(water: &str) -> WaterOverview {
        let mut stations = sample_overview().stations;
        for station in &mut stations {
            station.water = water.into();
            station.unit = "cm".into();
        }
        WaterOverview {
            water: water.into(),
            generated_at_ms: 1_755_000_000_000,
            fetched_at_ms: 1_755_000_600_000,
            period: "P10D".into(),
            unit: "cm".into(),
            stations,
        }
    }

    #[test]
    fn water_overview_cache_roundtrips_and_scopes_exact_request_and_base() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        let rhein = sample_water_overview("Rhein");
        let upper = sample_water_overview("RHEIN");
        let mut base_b = sample_water_overview("Rhein");
        base_b.fetched_at_ms = 1_755_000_700_000;
        cache
            .store_water_overview("Rhein", &rhein, "https://api.example")
            .unwrap();
        cache
            .store_water_overview("RHEIN", &upper, "https://api.example")
            .unwrap();
        cache
            .store_water_overview("Rhein", &base_b, "https://other.example")
            .unwrap();

        let loaded = cache
            .load_water_overview("Rhein", "https://api.example")
            .unwrap();
        assert_eq!(loaded.water, "Rhein");
        assert_eq!(loaded.period, "P10D");
        assert_eq!(loaded.fetched_at_ms, 1_755_000_600_000);
        assert_eq!(loaded.stations.len(), 2);
        assert_eq!(loaded.stations[0].name, "FULL");
        assert!(loaded.stations[1].km.is_nan());
        assert_eq!(
            cache
                .load_water_overview("RHEIN", "https://api.example")
                .unwrap()
                .water,
            "RHEIN"
        );
        // A→B→A base switch must not overwrite base A's exact-request entry.
        assert_eq!(
            cache
                .load_water_overview("Rhein", "https://other.example")
                .unwrap()
                .fetched_at_ms,
            1_755_000_700_000
        );
        assert_eq!(
            cache
                .load_water_overview("Rhein", "https://api.example")
                .unwrap()
                .fetched_at_ms,
            1_755_000_600_000
        );
        assert!(matches!(
            cache.load_water_overview("rhein", "https://api.example"),
            Err(CoreError::NotFound(_))
        ));
        assert!(matches!(
            cache.load_water_overview("Rhein", "https://third.example"),
            Err(CoreError::NotFound(_))
        ));
        let path = tmp
            .path()
            .join(CACHE_VERSION_DIR)
            .join(water_overview_filename("https://api.example", "Rhein"));
        fs::write(&path, "{not json").unwrap();
        assert!(matches!(
            cache.load_water_overview("Rhein", "https://api.example"),
            Err(CoreError::Cache(_))
        ));
    }

    #[test]
    fn water_overview_cache_omits_negative_km_without_metric_on_store_and_load() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        let mut stored = sample_water_overview("ELBE");
        stored.stations[1].km = -220.1;
        cache
            .store_water_overview("ELBE", &stored, "https://api.example")
            .unwrap();
        let path = tmp
            .path()
            .join(CACHE_VERSION_DIR)
            .join(water_overview_filename("https://api.example", "ELBE"));
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let serialized = value["payload"]["stations"].as_array().unwrap();
        assert_eq!(serialized.len(), 1);
        assert_eq!(serialized[0]["name"], "FULL");

        // Simulate an older cached payload written before the filtering rule.
        let mut negative_no_metric = serialized[0].clone();
        negative_no_metric["id"] = serde_json::json!("elbe-prelouc");
        negative_no_metric["name"] = serde_json::json!("PRELOUC");
        negative_no_metric["km"] = serde_json::json!(-220.1);
        negative_no_metric["has_latest"] = serde_json::json!(false);
        let mut negative_with_metric = serialized[0].clone();
        negative_with_metric["id"] = serde_json::json!("lahn-marburg");
        negative_with_metric["name"] = serde_json::json!("MARBURG");
        negative_with_metric["km"] = serde_json::json!(-38.7);
        negative_with_metric["has_latest"] = serde_json::json!(true);
        let mut positive = serialized[0].clone();
        positive["id"] = serde_json::json!("elbe-dresden");
        positive["name"] = serde_json::json!("DRESDEN");
        positive["km"] = serde_json::json!(10.0);
        positive["has_latest"] = serde_json::json!(false);
        value["payload"]["stations"] =
            serde_json::json!([positive, negative_no_metric, negative_with_metric]);
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        let loaded = cache
            .load_water_overview("ELBE", "https://api.example")
            .unwrap();
        assert_eq!(
            loaded
                .stations
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>(),
            vec!["DRESDEN", "MARBURG"]
        );
        assert_eq!(loaded.stations[0].km, 10.0);
        assert_eq!(loaded.stations[1].km, -38.7);
        assert!(loaded.stations[1].has_latest);
    }

    #[test]
    fn water_cache_key_mismatch_and_schema_are_recoverable_misses() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        cache
            .store_water_overview(
                "Rhein",
                &sample_water_overview("Rhein"),
                "https://api.example",
            )
            .unwrap();
        let path = tmp
            .path()
            .join(CACHE_VERSION_DIR)
            .join(water_overview_filename("https://api.example", "Rhein"));
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        value["requested_water"] = serde_json::json!("RHEIN");
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(matches!(
            cache.load_water_overview("Rhein", "https://api.example"),
            Err(CoreError::NotFound(_))
        ));
        value["requested_water"] = serde_json::json!("Rhein");
        value["schema_version"] = serde_json::json!(999);
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(matches!(
            cache.load_water_overview("Rhein", "https://api.example"),
            Err(CoreError::Cache(_))
        ));

        // A well-formed but invalid payload must also be rejected on read.
        value["schema_version"] = serde_json::json!(WATER_OVERVIEW_SCHEMA_VERSION);
        value["payload"]["water"] = serde_json::json!("DONAU");
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(matches!(
            cache.load_water_overview("Rhein", "https://api.example"),
            Err(CoreError::Cache(_))
        ));
        value["payload"]["water"] = serde_json::json!("Rhein");
        value["payload"]["stations"][0]["unit"] = serde_json::json!("m");
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(matches!(
            cache.load_water_overview("Rhein", "https://api.example"),
            Err(CoreError::Cache(_))
        ));
        assert!(cache
            .store_water_overview(
                "Rhein",
                &sample_water_overview("DONAU"),
                "https://api.example"
            )
            .is_err());
    }

    #[test]
    fn invalid_water_refresh_does_not_replace_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        cache
            .store_water_overview(
                "Rhein",
                &sample_water_overview("Rhein"),
                "https://api.example",
            )
            .unwrap();
        let bad: crate::models::WaterOverviewResponse = serde_json::from_str(
            r#"{"water":"DONAU","generated_at":"not-a-date","period":"P10D","unit":"cm","stations":[]}"#,
        )
        .unwrap();
        assert!(crate::domain::WaterOverview::from_response(&bad, "Rhein", 1).is_err());
        let loaded = cache
            .load_water_overview("Rhein", "https://api.example")
            .unwrap();
        assert_eq!(loaded.water, "Rhein");
        assert_eq!(loaded.stations.len(), 2);
    }

    #[test]
    fn failed_invalid_overview_refresh_does_not_replace_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = temp_cache(tmp.path());
        let overview = sample_overview();
        cache
            .store_map_overview(&overview, "https://api.example")
            .unwrap();
        // Validation failures in the mapping path never reach a cache write.
        let bad: crate::models::MapOverviewResponse = serde_json::from_str(
            r#"{"generated_at":"not-a-date","period":"P90D","unit":"cm","stations":[]}"#,
        )
        .unwrap();
        assert!(crate::domain::MapOverview::from_response(&bad, 1).is_err());
        let bad_unit: crate::models::MapOverviewResponse = serde_json::from_str(
            r#"{"generated_at":"2026-12-25T08:30:17Z","period":"P90D","unit":" ","stations":[]}"#,
        )
        .unwrap();
        assert!(crate::domain::MapOverview::from_response(&bad_unit, 1).is_err());
        let loaded = cache.load_map_overview("https://api.example").unwrap();
        assert_eq!(loaded.stations.len(), 2);
        assert_eq!(loaded.stations[0].name, "FULL");
    }
}
