//! Processed, FFI-friendly domain types derived from API payloads.
//!
//! Missing numeric values are represented as `f64::NAN` in memory. Never
//! serialize these directly to JSON (serde turns NaN into null which cannot
//! deserialize back into f64); the cache converts them to/from `Option<f64>`.

use std::collections::HashSet;

use chrono::DateTime;

use crate::error::{CoreError, CoreResult};
use crate::models::{
    ExternalId, MapOverviewResponse, NavigationState, Station, StationCharacteristic,
    StationSummaryResponse, WaterOverviewResponse,
};
use unicode_casefold::UnicodeCaseFold;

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
    /// `gauge`, `normalnull`, or empty when unknown/absent.
    pub datum: String,
    pub history: Vec<MeasurementPoint>,
    /// Finite gauge/reference characteristics in API order.
    pub characteristics: Vec<StationCharacteristic>,
    /// Server-provided navigation states (never recomputed locally).
    pub navigation_state: NavigationState,
    /// Main-flow same-water neighbor links; None means unavailable.
    pub upstream_same_water_station_id: Option<String>,
    pub downstream_same_water_station_id: Option<String>,
    /// Time this payload was fetched (epoch ms), used for offline/cache display.
    pub fetched_at_ms: i64,
}

/// Validate and normalize an API/cache main-flow neighbor ID using the same
/// rules on both paths. Missing, malformed, legacy UUID, or self-linking IDs
/// become unavailable.
pub(crate) fn normalize_navigation_neighbor_id(
    raw: Option<&str>,
    station_id: &str,
) -> Option<String> {
    let id = raw?.trim();
    if id.is_empty()
        || !crate::client::is_valid_station_id(id)
        || crate::migration::is_legacy_uuid(id)
        || id.eq_ignore_ascii_case(station_id.trim())
    {
        return None;
    }
    Some(id.to_string())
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

/// Processed map-overview payload for the map landing screen.
#[derive(Debug, Clone)]
pub struct MapOverview {
    pub generated_at_ms: i64,
    pub fetched_at_ms: i64,
    pub period: String,
    pub unit: String,
    pub stations: Vec<MapStation>,
}

/// One station's map-overview data. Missing numerics use `NaN` only in memory
/// and are converted to `Option` by the cache.
#[derive(Debug, Clone)]
pub struct MapStation {
    pub id: String,
    pub name: String,
    pub water: String,
    pub km: f64,
    pub latitude: f64,
    pub longitude: f64,
    pub is_active: bool,
    pub is_collectable: bool,
    pub is_stale: bool,
    /// `gauge`, `normalnull`, or empty when unknown/absent.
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

/// Processed single-water overview payload ordered origin to mouth.
#[derive(Debug, Clone)]
pub struct WaterOverview {
    pub water: String,
    pub generated_at_ms: i64,
    pub fetched_at_ms: i64,
    pub period: String,
    pub unit: String,
    pub stations: Vec<MapStation>,
}

pub const MAP_OVERVIEW_CACHE_MAX_AGE_MS: i64 = 60 * 60 * 1000;

pub fn fold_case(input: &str) -> String {
    input.case_fold().collect()
}

pub fn parse_timestamp_ms(ts: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(ts)
        .ok()
        .map(|dt| dt.timestamp_millis())
}

pub fn opt_f64(value: Option<f64>) -> f64 {
    value.unwrap_or(f64::NAN)
}

fn finite_or_nan(value: Option<f64>) -> f64 {
    match value {
        Some(v) if v.is_finite() => v,
        _ => f64::NAN,
    }
}

pub fn normalize_trend_status(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "rising" => "rising",
        "falling" => "falling",
        "stable" => "stable",
        _ => "unknown",
    }
    .to_string()
}

pub fn normalize_level_status(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "near_low" => "near_low",
        "normal" => "normal",
        "near_high" => "near_high",
        _ => "unknown",
    }
    .to_string()
}

pub fn normalize_datum(raw: Option<&str>) -> String {
    match raw.map(|d| d.trim().to_ascii_lowercase()).as_deref() {
        Some("gauge") => "gauge",
        Some("normalnull") => "normalnull",
        _ => "",
    }
    .to_string()
}

pub fn effective_marker_state(
    is_active: bool,
    is_collectable: bool,
    is_stale: bool,
    has_latest: bool,
    trend_status: &str,
) -> String {
    if !is_active || !is_collectable || is_stale || !has_latest {
        return "unknown".to_string();
    }
    normalize_trend_status(trend_status)
}

impl MapStation {
    fn from_api(s: &crate::models::MapOverviewStation, response_unit: &str) -> Self {
        let trend_status = normalize_trend_status(&s.trend_status);
        let level_status = normalize_level_status(&s.level_status);
        // Range and level statuses share the same enum values.
        let range_status = normalize_level_status(&s.range_status);
        let has_latest = s.latest.is_some();
        let (latest_value, measured_at_ms, latest_unit) = match s.latest.as_ref() {
            Some(latest) => (
                if latest.value.is_finite() {
                    latest.value
                } else {
                    f64::NAN
                },
                parse_timestamp_ms(&latest.timestamp).unwrap_or(0),
                latest.unit.clone(),
            ),
            None => (f64::NAN, 0, String::new()),
        };
        let has_stats = s.stats.is_some();
        let (stats_min, stats_max, stats_start_ms, stats_end_ms, stats_observation_count) =
            match s.stats.as_ref() {
                Some(stats) => (
                    finite_or_nan(stats.min),
                    finite_or_nan(stats.max),
                    parse_timestamp_ms(&stats.start).unwrap_or(0),
                    parse_timestamp_ms(&stats.end).unwrap_or(0),
                    stats.observation_count.min(i64::MAX as u64) as i64,
                ),
                None => (f64::NAN, f64::NAN, 0, 0, 0),
            };
        let unit = if !latest_unit.is_empty() {
            latest_unit
        } else if !response_unit.is_empty() {
            response_unit.to_string()
        } else {
            "cm".to_string()
        };
        let marker_state = effective_marker_state(
            s.is_active,
            s.is_collectable,
            s.is_stale,
            has_latest,
            &trend_status,
        );
        MapStation {
            id: s.id.clone(),
            name: s.name.clone(),
            water: s.water.clone(),
            km: finite_or_nan(s.location.km),
            latitude: finite_or_nan(s.location.latitude),
            longitude: finite_or_nan(s.location.longitude),
            is_active: s.is_active,
            is_collectable: s.is_collectable,
            is_stale: s.is_stale,
            datum: normalize_datum(s.datum.as_deref()),
            has_latest,
            latest_value,
            measured_at_ms,
            unit,
            change_1day: finite_or_nan(s.trend.p1d),
            change_3day: finite_or_nan(s.trend.p3d),
            change_7day: finite_or_nan(s.trend.p7d),
            has_stats,
            stats_min,
            stats_max,
            stats_start_ms,
            stats_end_ms,
            stats_observation_count,
            trend_status,
            level_status,
            range_status,
            marker_state,
        }
    }
}

impl MapOverview {
    pub fn from_response(response: &MapOverviewResponse, fetched_at_ms: i64) -> CoreResult<Self> {
        let generated_at_ms = parse_timestamp_ms(&response.generated_at)
            .ok_or_else(|| CoreError::Parse("map overview missing/invalid generated_at".into()))?;
        if response.unit.trim().is_empty() {
            return Err(CoreError::Parse("map overview missing unit".into()));
        }
        let stations = response
            .stations
            .iter()
            .map(|s| MapStation::from_api(s, &response.unit))
            .collect();
        Ok(MapOverview {
            generated_at_ms,
            fetched_at_ms,
            period: response.period.clone(),
            unit: response.unit.clone(),
            stations,
        })
    }
}

pub fn is_river_view_station(station: &MapStation) -> bool {
    !(station.km.is_finite() && station.km < 0.0 && !station.has_latest)
}

impl WaterOverview {
    pub fn retain_river_view_stations(&mut self) {
        self.stations.retain(is_river_view_station);
    }

    pub fn validate_contract(&self, requested_water: &str) -> CoreResult<()> {
        let requested = requested_water.trim();
        if requested.is_empty() || requested == "." || requested == ".." {
            return Err(CoreError::InvalidRequest("water name is invalid".into()));
        }
        let canonical = self.water.trim();
        if canonical.is_empty() {
            return Err(CoreError::Parse("water overview missing water".into()));
        }
        if fold_case(canonical) != fold_case(requested) {
            return Err(CoreError::Parse(
                "water overview echoed water does not match request".into(),
            ));
        }
        if self.period != "P10D" {
            return Err(CoreError::Parse("water overview unexpected period".into()));
        }
        if self.unit != "cm" {
            return Err(CoreError::Parse("water overview unexpected unit".into()));
        }
        for station in &self.stations {
            if !station.is_active {
                return Err(CoreError::Parse(
                    "water overview contains inactive station".into(),
                ));
            }
            if !crate::client::is_valid_station_id(&station.id) {
                return Err(CoreError::Parse(
                    "water overview contains invalid station id".into(),
                ));
            }
            if station.water.trim() != canonical {
                return Err(CoreError::Parse(
                    "water overview station water does not match canonical water".into(),
                ));
            }
            if station.unit != "cm" {
                return Err(CoreError::Parse(
                    "water overview station unit does not match overview unit".into(),
                ));
            }
        }
        Ok(())
    }

    pub fn from_response(
        response: &WaterOverviewResponse,
        requested_water: &str,
        fetched_at_ms: i64,
    ) -> CoreResult<Self> {
        let requested = requested_water.trim();
        if requested.is_empty() || requested == "." || requested == ".." {
            return Err(CoreError::InvalidRequest("water name is invalid".into()));
        }
        let canonical = response.water.trim();
        if canonical.is_empty() {
            return Err(CoreError::Parse("water overview missing water".into()));
        }
        if fold_case(canonical) != fold_case(requested) {
            return Err(CoreError::Parse(
                "water overview echoed water does not match request".into(),
            ));
        }
        if response.period != "P10D" {
            return Err(CoreError::Parse("water overview unexpected period".into()));
        }
        if response.unit != "cm" {
            return Err(CoreError::Parse("water overview unexpected unit".into()));
        }
        let generated_at_ms = parse_timestamp_ms(&response.generated_at).ok_or_else(|| {
            CoreError::Parse("water overview missing/invalid generated_at".into())
        })?;
        let mut stations = Vec::with_capacity(response.stations.len());
        for station in &response.stations {
            if !station.is_active {
                return Err(CoreError::Parse(
                    "water overview contains inactive station".into(),
                ));
            }
            if !crate::client::is_valid_station_id(&station.id) {
                return Err(CoreError::Parse(
                    "water overview contains invalid station id".into(),
                ));
            }
            if station.water.trim() != canonical {
                return Err(CoreError::Parse(
                    "water overview station water does not match canonical water".into(),
                ));
            }
            stations.push(MapStation::from_api(station, &response.unit));
        }
        let mut overview = WaterOverview {
            water: canonical.to_string(),
            generated_at_ms,
            fetched_at_ms,
            period: response.period.clone(),
            unit: response.unit.clone(),
            stations,
        };
        // Shared contract check also rejects conflicting per-station units
        // inherited from latest.unit by the map-station mapper.
        overview.validate_contract(requested)?;
        overview.retain_river_view_stations();
        Ok(overview)
    }
}

/// Neutral map stations built from the cached station catalog when no map
/// overview is available.
pub fn catalog_to_map_stations(stations: &[StationSummary]) -> Vec<MapStation> {
    stations
        .iter()
        .map(|s| MapStation {
            id: s.id.clone(),
            name: s.name.clone(),
            water: s.water.clone(),
            km: s.km,
            latitude: s.latitude,
            longitude: s.longitude,
            is_active: true,
            is_collectable: false,
            is_stale: false,
            datum: String::new(),
            has_latest: false,
            latest_value: f64::NAN,
            measured_at_ms: 0,
            unit: "cm".to_string(),
            change_1day: f64::NAN,
            change_3day: f64::NAN,
            change_7day: f64::NAN,
            has_stats: false,
            stats_min: f64::NAN,
            stats_max: f64::NAN,
            stats_start_ms: 0,
            stats_end_ms: 0,
            stats_observation_count: 0,
            trend_status: "unknown".to_string(),
            level_status: "unknown".to_string(),
            range_status: "unknown".to_string(),
            marker_state: "unknown".to_string(),
        })
        .collect()
}

fn next_water_seed(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Distinct non-empty trimmed catalog water names, sorted by Unicode case-fold
/// order while preserving each exact catalog spelling.
pub fn distinct_water_names(stations: &[StationSummary]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for station in stations {
        let water = station.water.trim();
        if water.is_empty() || !seen.insert(water) {
            continue;
        }
        names.push(water.to_string());
    }
    names.sort_by(|a, b| fold_case(a).cmp(&fold_case(b)).then_with(|| a.cmp(b)));
    names
}

fn suggested_waters(
    stations: &[StationSummary],
    distinct: &[String],
    favorites: &[crate::migration::RecentStation],
    seed: u64,
    limit: usize,
) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let mut listed = HashSet::new();
    let mut out = Vec::with_capacity(limit);
    for favorite in favorites {
        if out.len() >= limit {
            break;
        }
        let fav_id = favorite.id.trim();
        if fav_id.is_empty() {
            continue;
        }
        let Some(row) = stations
            .iter()
            .find(|station| station.id.eq_ignore_ascii_case(fav_id))
        else {
            continue;
        };
        let water = row.water.trim();
        if water.is_empty() || !listed.insert(water.to_string()) {
            continue;
        }
        out.push(water.to_string());
    }
    if out.len() >= limit {
        return out;
    }
    let mut fillers: Vec<&String> = distinct
        .iter()
        .filter(|water| !listed.contains(*water))
        .collect();
    let mut state = seed;
    for i in (1..fillers.len()).rev() {
        let j = (next_water_seed(&mut state) as usize) % (i + 1);
        fillers.swap(i, j);
    }
    for water in fillers.into_iter().take(limit - out.len()) {
        out.push(water.clone());
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaterSearchResult {
    pub results: Vec<String>,
    pub suggestions: bool,
}

/// Local water search over the station catalog: short queries return capped
/// favorite-first suggestions with seeded random fillers, 2+ trimmed chars
/// filter by Unicode case-folded substring preserving exact spelling/order.
pub fn search_waters(
    stations: &[StationSummary],
    favorites: &[crate::migration::RecentStation],
    query: &str,
    seed: u64,
    suggestion_limit: usize,
) -> WaterSearchResult {
    let distinct = distinct_water_names(stations);
    let trimmed = query.trim();
    if trimmed.chars().count() < 2 {
        return WaterSearchResult {
            results: suggested_waters(stations, &distinct, favorites, seed, suggestion_limit),
            suggestions: true,
        };
    }
    let needle = fold_case(trimmed);
    WaterSearchResult {
        results: distinct
            .into_iter()
            .filter(|water| fold_case(water).contains(&needle))
            .collect(),
        suggestions: false,
    }
}

pub fn map_overview_needs_refresh(fetched_at_ms: i64, now_ms: i64) -> bool {
    if fetched_at_ms <= 0 {
        return true;
    }
    let age = now_ms - fetched_at_ms;
    !(0..=MAP_OVERVIEW_CACHE_MAX_AGE_MS).contains(&age)
}

pub fn map_freshness_state(fetched_at_ms: i64, now_ms: i64, refresh_failed: bool) -> String {
    if refresh_failed {
        "failed".to_string()
    } else if map_overview_needs_refresh(fetched_at_ms, now_ms) {
        "stale".to_string()
    } else {
        "fresh".to_string()
    }
}

/// True when a background cover refresh should run for the current payload.
/// Missing/invalid timestamps and future timestamps (negative age) are due;
/// non-positive intervals never trigger and arithmetic is overflow-safe.
pub fn cover_refresh_due(last_refresh_ms: i64, now_ms: i64, interval_ms: i64) -> bool {
    if interval_ms <= 0 {
        return false;
    }
    if last_refresh_ms <= 0 || now_ms < last_refresh_ms {
        return true;
    }
    now_ms.saturating_sub(last_refresh_ms) >= interval_ms
}

pub fn valid_coordinate(lat: f64, lon: f64) -> bool {
    lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
}

pub fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const R: f64 = 6371.0;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    let a = a.clamp(0.0, 1.0);
    2.0 * R * a.sqrt().atan2((1.0 - a).sqrt())
}

#[derive(Debug, Clone, PartialEq)]
pub struct NearbyStation {
    pub id: String,
    pub name: String,
    pub water: String,
    pub latitude: f64,
    pub longitude: f64,
    pub distance_km: f64,
}

/// Return up to `limit` closest stations with valid coordinates, sorted by
/// distance then ID. Invalid records are skipped before deduplication, so the
/// first valid occurrence of an ID wins.
pub fn nearest_stations(
    stations: &[StationSummary],
    lat: f64,
    lon: f64,
    limit: usize,
) -> Vec<NearbyStation> {
    if !valid_coordinate(lat, lon) || limit == 0 {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut ranked: Vec<NearbyStation> = Vec::new();
    for station in stations {
        if station.id.is_empty() || !valid_coordinate(station.latitude, station.longitude) {
            continue;
        }
        if !seen.insert(station.id.to_ascii_lowercase()) {
            continue;
        }
        ranked.push(NearbyStation {
            id: station.id.clone(),
            name: station.name.clone(),
            water: station.water.clone(),
            latitude: station.latitude,
            longitude: station.longitude,
            distance_km: haversine_km(lat, lon, station.latitude, station.longitude),
        });
    }
    ranked.sort_by(|a, b| {
        a.distance_km
            .total_cmp(&b.distance_km)
            .then_with(|| a.id.cmp(&b.id))
    });
    ranked.truncate(limit);
    ranked
}

pub const LOCATION_FRESH_TOLERANCE_MS: i64 = 5_000;
pub const LOCATION_HINT_MAX_AGE_MS: i64 = 5 * 60 * 1000;

/// Classify a fix timestamp relative to the request start and current time.
/// Returns "fresh", "hint", or "invalid". A fix is fresh only within the
/// request-start window (with symmetric clock tolerance); older valid fixes
/// within the hint age are "hint"; future/out-of-range stamps are invalid.
pub fn classify_location_fix(
    fix_timestamp_ms: i64,
    request_started_ms: i64,
    now_ms: i64,
) -> String {
    if fix_timestamp_ms <= 0
        || request_started_ms <= 0
        || now_ms <= 0
        || fix_timestamp_ms > now_ms.saturating_add(LOCATION_FRESH_TOLERANCE_MS)
    {
        return "invalid".to_string();
    }
    if fix_timestamp_ms >= request_started_ms.saturating_sub(LOCATION_FRESH_TOLERANCE_MS) {
        return "fresh".to_string();
    }
    let age = now_ms.saturating_sub(fix_timestamp_ms);
    if (0..=LOCATION_HINT_MAX_AGE_MS).contains(&age) {
        return "hint".to_string();
    }
    "invalid".to_string()
}

/// Last-known positions are usable as hints only within the 5-minute age window.
pub fn last_known_hint_allowed(timestamp_ms: i64, now_ms: i64) -> bool {
    if timestamp_ms <= 0 || now_ms <= 0 {
        return false;
    }
    let age = now_ms.saturating_sub(timestamp_ms);
    (0..=LOCATION_HINT_MAX_AGE_MS).contains(&age)
}

pub fn hint_is_newer(candidate_timestamp_ms: i64, existing_timestamp_ms: i64) -> bool {
    candidate_timestamp_ms > existing_timestamp_ms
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
    pub fn from_summary(summary: &StationSummaryResponse, fetched_at_ms: i64) -> CoreResult<Self> {
        summary.validate_for(&summary.station.id)?;
        let station = &summary.station;
        let wl = summary.water_level.as_ref().expect("validated summary");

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

        Ok(StationMetrics {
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
            unit: wl.unit.clone(),
            datum: normalize_datum(wl.datum.as_deref()),
            history,
            characteristics: summary.domain_characteristics(),
            navigation_state: summary.domain_navigation_state(),
            upstream_same_water_station_id: normalize_navigation_neighbor_id(
                station.upstream_same_water_station_id.as_deref(),
                &station.id,
            ),
            downstream_same_water_station_id: normalize_navigation_neighbor_id(
                station.downstream_same_water_station_id.as_deref(),
                &station.id,
            ),
            fetched_at_ms,
        })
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
        let m = StationMetrics::from_summary(&parsed, 1_755_000_600_000).unwrap();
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
        let m = StationMetrics::from_summary(&parsed, 42).unwrap();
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
    fn summary_maps_and_validates_main_flow_navigation_links() {
        let summary = |station_id: &str, extra: serde_json::Value| {
            let mut station = serde_json::json!({
                "id": station_id, "name": "X", "water": "R",
                "location": {}, "external_ids": []
            });
            if let Some(obj) = station.as_object_mut() {
                if let Some(extra_obj) = extra.as_object() {
                    for (k, v) in extra_obj {
                        obj.insert(k.clone(), v.clone());
                    }
                }
            }
            let json = serde_json::json!({
                "station": station,
                "water_level": {
                    "station_id": station_id, "unit": "cm",
                    "latest": null, "trend": {}, "observations": []
                }
            });
            let parsed: StationSummaryResponse = serde_json::from_value(json).unwrap();
            let m = StationMetrics::from_summary(&parsed, 0).unwrap();
            (
                m.upstream_same_water_station_id,
                m.downstream_same_water_station_id,
            )
        };

        let (up, down) = summary(
            "rhein-mannheim",
            serde_json::json!({
                "upstream_same_water_station_id": "rhein-speyer",
                "downstream_same_water_station_id": "rhein-worms"
            }),
        );
        assert_eq!(up.as_deref(), Some("rhein-speyer"));
        assert_eq!(down.as_deref(), Some("rhein-worms"));

        let (up, down) = summary(
            "rhein-mannheim",
            serde_json::json!({
                "upstream_same_water_station_id": "  RHEIN-SPEYER  ",
                "downstream_same_water_station_id": "Rhein-Worms"
            }),
        );
        assert_eq!(up.as_deref(), Some("RHEIN-SPEYER"));
        assert_eq!(down.as_deref(), Some("Rhein-Worms"));

        // Missing fields (older server) become unavailable.
        let (up, down) = summary("rhein-mannheim", serde_json::json!({}));
        assert!(up.is_none() && down.is_none());

        let cases = [
            (
                serde_json::json!({
                    "upstream_same_water_station_id": null,
                    "downstream_same_water_station_id": "rhein-worms"
                }),
                None,
                Some("rhein-worms"),
            ),
            (
                serde_json::json!({
                    "upstream_same_water_station_id": " ",
                    "downstream_same_water_station_id": ""
                }),
                None,
                None,
            ),
            (
                serde_json::json!({
                    "upstream_same_water_station_id": "bad/id",
                    "downstream_same_water_station_id": "../admin"
                }),
                None,
                None,
            ),
            (
                serde_json::json!({
                    "upstream_same_water_station_id": "RHEIN-MANNHEIM",
                    "downstream_same_water_station_id": "rhein-worms"
                }),
                None,
                Some("rhein-worms"),
            ),
            (
                serde_json::json!({
                    "upstream_same_water_station_id": "57090802-C51A-4D09-8340-B4453CD0E1F5",
                    "downstream_same_water_station_id": "rhein-worms"
                }),
                None,
                Some("rhein-worms"),
            ),
            (
                serde_json::json!({
                    "upstream_same_water_station_id": 123,
                    "downstream_same_water_station_id": ["rhein-worms"]
                }),
                None,
                None,
            ),
        ];
        for (extra, expected_up, expected_down) in cases {
            let (up, down) = summary("rhein-mannheim", extra.clone());
            assert_eq!(up.as_deref(), expected_up, "upstream case {extra}");
            assert_eq!(down.as_deref(), expected_down, "downstream case {extra}");
        }
    }

    #[test]
    fn cover_refresh_due_handles_boundaries_and_clock_edges() {
        let interval = 15 * 60 * 1000;
        let now = 10_000_000_000i64;
        assert!(cover_refresh_due(0, now, interval));
        assert!(cover_refresh_due(-5, now, interval));
        assert!(cover_refresh_due(now + 1, now, interval));
        assert!(!cover_refresh_due(now, now, interval));
        assert!(cover_refresh_due(now - interval, now, interval));
        assert!(cover_refresh_due(now - interval - 1, now, interval));
        assert!(!cover_refresh_due(now - interval + 1, now, interval));
        assert!(!cover_refresh_due(now - 1, now, interval));
        assert!(!cover_refresh_due(now - 1, now, 0));
        assert!(!cover_refresh_due(0, now, -1));
        assert!(cover_refresh_due(i64::MIN, now, i64::MAX));
        assert!(!cover_refresh_due(1, i64::MAX, i64::MAX));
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

    fn overview_json() -> String {
        r#"{
            "generated_at": "2026-12-25T08:30:17Z",
            "period": "P90D",
            "unit": "cm",
            "stations": [
                {
                    "id": "full", "name": "FULL", "water": "RHEIN",
                    "location": {"km": 10.0, "latitude": 49.5, "longitude": 8.5},
                    "is_active": true, "is_collectable": true, "datum": "gauge", "is_stale": false,
                    "latest": {"timestamp": "2026-12-25T08:00:00Z", "value": 200.0, "unit": "cm"},
                    "trend": {"p1d": 6.0, "p3d": 2.0, "p7d": -1.0},
                    "stats": {"start": "2026-09-26T08:00:00Z", "end": "2026-12-25T08:00:00Z", "min": 100.0, "max": 300.0, "observation_count": 10},
                    "trend_status": "rising", "level_status": "near_low", "range_status": "near_high"
                },
                {
                    "id": "nn", "name": "NN", "water": "DONAU",
                    "location": {"km": null, "latitude": null, "longitude": null},
                    "is_active": true, "is_collectable": true, "datum": "normalnull", "is_stale": false,
                    "latest": {"timestamp": "2026-12-25T08:00:00Z", "value": 500.0, "unit": "cm"},
                    "trend": {"p1d": -6.0, "p7d": 1.0},
                    "stats": null,
                    "trend_status": "falling", "level_status": "normal", "range_status": "unknown"
                },
                {
                    "id": "absent-datum", "name": "ABSENT", "water": "ELBE",
                    "location": {"km": 1.0, "latitude": 50.0, "longitude": 9.0},
                    "is_active": true, "is_collectable": false, "is_stale": true,
                    "latest": null,
                    "trend": {},
                    "stats": null,
                    "trend_status": "bogus", "level_status": "bogus", "range_status": ""
                }
            ]
        }"#
        .to_string()
    }

    #[test]
    fn maps_overview_and_normalizes_optional_fields() {
        let response: MapOverviewResponse = serde_json::from_str(&overview_json()).unwrap();
        let overview = MapOverview::from_response(&response, 1_755_000_600_000).unwrap();
        assert_eq!(
            overview.generated_at_ms,
            parse_timestamp_ms("2026-12-25T08:30:17Z").unwrap()
        );
        assert_eq!(overview.fetched_at_ms, 1_755_000_600_000);
        assert_eq!(overview.stations.len(), 3);

        let full = &overview.stations[0];
        assert_eq!(full.datum, "gauge");
        assert!(full.has_latest);
        assert_eq!(full.latest_value, 200.0);
        assert_eq!(full.change_1day, 6.0);
        assert_eq!(full.trend_status, "rising");
        assert_eq!(full.level_status, "near_low");
        assert_eq!(full.range_status, "near_high");
        assert_eq!(full.marker_state, "rising");
        assert!(full.has_stats);
        assert_eq!(full.stats_observation_count, 10);

        let nn = &overview.stations[1];
        assert_eq!(nn.datum, "normalnull");
        assert!(nn.km.is_nan());
        assert!(nn.change_3day.is_nan());
        assert_eq!(nn.change_7day, 1.0);
        assert!(!nn.has_stats);
        assert!(nn.stats_min.is_nan());
        assert_eq!(nn.trend_status, "falling");
        assert_eq!(nn.marker_state, "falling");

        let absent = &overview.stations[2];
        assert_eq!(absent.datum, "");
        assert!(!absent.has_latest);
        assert!(absent.latest_value.is_nan());
        assert_eq!(absent.trend_status, "unknown");
        assert_eq!(absent.level_status, "unknown");
        assert_eq!(absent.range_status, "unknown");
        assert_eq!(absent.marker_state, "unknown");
    }

    #[test]
    fn overview_requires_valid_generated_at_and_unit() {
        let mut response: MapOverviewResponse = serde_json::from_str(&overview_json()).unwrap();
        response.generated_at = "not-a-date".into();
        assert!(matches!(
            MapOverview::from_response(&response, 0),
            Err(CoreError::Parse(_))
        ));
        let mut response: MapOverviewResponse = serde_json::from_str(&overview_json()).unwrap();
        response.unit = " ".into();
        assert!(matches!(
            MapOverview::from_response(&response, 0),
            Err(CoreError::Parse(_))
        ));
    }

    fn water_overview_json(water: &str, stations: &str) -> String {
        format!(
            r#"{{
                "water": "{water}",
                "generated_at": "2026-12-25T08:30:17Z",
                "period": "P10D",
                "unit": "cm",
                "stations": {stations}
            }}"#
        )
    }

    fn river_station_json(id: &str, water: &str, active: bool) -> String {
        format!(
            r#"{{
                "id": "{id}", "name": "{id}", "water": "{water}",
                "location": {{"km": 10.0, "latitude": 49.5, "longitude": 8.5}},
                "is_active": {active}, "is_collectable": true, "datum": "gauge", "is_stale": false,
                "latest": null, "trend": {{}}, "stats": null,
                "trend_status": "stable", "level_status": "normal", "range_status": "normal"
            }}"#
        )
    }

    #[test]
    fn maps_water_overview_preserves_order_and_validates_contract() {
        let stations = format!(
            "[{}, {}]",
            river_station_json("first", "RHEIN", true),
            river_station_json("second", "RHEIN", true)
        );
        let json = water_overview_json("RHEIN", &stations);
        let response: WaterOverviewResponse = serde_json::from_str(&json).unwrap();
        let overview = WaterOverview::from_response(&response, "  rhein  ", 123).unwrap();
        assert_eq!(overview.water, "RHEIN");
        assert_eq!(overview.period, "P10D");
        assert_eq!(overview.unit, "cm");
        assert_eq!(overview.fetched_at_ms, 123);
        assert_eq!(overview.stations[0].id, "first");
        assert_eq!(overview.stations[1].id, "second");

        // Unicode full case folding is accepted for echo validation.
        let strasse = water_overview_json(
            "Straße",
            &format!("[{}]", river_station_json("s", "Straße", true)),
        );
        let response: WaterOverviewResponse = serde_json::from_str(&strasse).unwrap();
        assert_eq!(
            WaterOverview::from_response(&response, "STRASSE", 1)
                .unwrap()
                .water,
            "Straße"
        );

        let wrong_echo = water_overview_json("DONAU", &stations);
        let response: WaterOverviewResponse = serde_json::from_str(&wrong_echo).unwrap();
        assert!(matches!(
            WaterOverview::from_response(&response, "Rhein", 1),
            Err(CoreError::Parse(_))
        ));

        for bad in [
            water_overview_json("RHEIN", "[]").replace("P10D", "P90D"),
            water_overview_json("RHEIN", "[]").replace("\"cm\"", "\"m\""),
            water_overview_json("", "[]"),
            water_overview_json(
                "RHEIN",
                &format!("[{}]", river_station_json("inactive", "RHEIN", false)),
            ),
            water_overview_json(
                "RHEIN",
                &format!("[{}]", river_station_json("", "RHEIN", true)),
            ),
            water_overview_json(
                "RHEIN",
                &format!("[{}]", river_station_json("bad/id", "RHEIN", true)),
            ),
            water_overview_json(
                "RHEIN",
                &format!("[{}]", river_station_json("other", "DONAU", true)),
            ),
            water_overview_json("RHEIN", "[]").replace("2026-12-25T08:30:17Z", "bad"),
        ] {
            let response: WaterOverviewResponse = serde_json::from_str(&bad).unwrap();
            assert!(WaterOverview::from_response(&response, "Rhein", 1).is_err());
        }
        assert!(WaterOverview::from_response(&response, " ", 1).is_err());
        assert!(WaterOverview::from_response(&response, ".", 1).is_err());
        assert!(WaterOverview::from_response(&response, "..", 1).is_err());

        let wrong_row_unit = water_overview_json(
            "RHEIN",
            &format!("[{}]", river_station_json("u", "RHEIN", true).replace(
                "\"latest\": null",
                "\"latest\": {\"timestamp\":\"2026-12-25T08:00:00Z\",\"value\":17.0,\"unit\":\"m\"}"
            )),
        );
        let response: WaterOverviewResponse = serde_json::from_str(&wrong_row_unit).unwrap();
        assert!(WaterOverview::from_response(&response, "Rhein", 1).is_err());
    }

    #[test]
    fn maps_water_overview_omits_negative_km_without_metric_preserving_order() {
        let negative_no_metric =
            river_station_json("prelouc", "ELBE", true).replace("\"km\": 10.0", "\"km\": -220.1");
        let negative_with_metric = river_station_json("marburg", "ELBE", true)
            .replace("\"km\": 10.0", "\"km\": -38.7")
            .replace(
                "\"latest\": null",
                "\"latest\": {\"timestamp\":\"2026-12-29T16:00:00Z\",\"value\":216.0,\"unit\":\"cm\"}",
            );
        let missing_km =
            river_station_json("missing-km", "ELBE", true).replace("\"km\": 10.0", "\"km\": null");
        let zero_km =
            river_station_json("mouth", "ELBE", true).replace("\"km\": 10.0", "\"km\": 0.0");
        let positive = river_station_json("dresden", "ELBE", true);
        let stations = format!(
            "[{negative_no_metric}, {}, {}, {}, {negative_with_metric}, {positive}]",
            river_station_json("first", "ELBE", true),
            missing_km,
            zero_km
        );
        let json = water_overview_json("ELBE", &stations);
        let response: WaterOverviewResponse = serde_json::from_str(&json).unwrap();
        let overview = WaterOverview::from_response(&response, "ELBE", 1).unwrap();
        assert_eq!(
            overview
                .stations
                .iter()
                .map(|s| s.id.as_str())
                .collect::<Vec<_>>(),
            vec!["first", "missing-km", "mouth", "marburg", "dresden"]
        );
        assert!(overview.stations[1].km.is_nan());
        assert!(!overview.stations[1].has_latest);
        assert_eq!(overview.stations[2].km, 0.0);
        assert_eq!(overview.stations[3].km, -38.7);
        assert!(overview.stations[3].has_latest);
        assert_eq!(overview.stations[4].km, 10.0);
    }

    #[test]
    fn refresh_and_freshness_rules_handle_clock_skew() {
        let now = 10_000_000_000;
        assert!(map_overview_needs_refresh(0, now));
        assert!(!map_overview_needs_refresh(now - 3_600_000, now));
        assert!(map_overview_needs_refresh(now - 3_600_001, now));
        assert!(map_overview_needs_refresh(now + 1, now));
        assert_eq!(map_freshness_state(now - 1000, now, false), "fresh");
        assert_eq!(map_freshness_state(now - 3_600_001, now, false), "stale");
        assert_eq!(map_freshness_state(now - 1000, now, true), "failed");
    }

    #[test]
    fn catalog_fallback_stations_are_neutral_and_quantized() {
        let catalog = vec![StationSummary {
            id: "x".into(),
            name: "X".into(),
            water: "R".into(),
            km: f64::NAN,
            latitude: 49.0,
            longitude: 8.0,
            external_ids: vec![],
        }];
        let mapped = catalog_to_map_stations(&catalog);
        assert_eq!(mapped.len(), 1);
        assert_eq!(mapped[0].id, "x");
        assert_eq!(mapped[0].latitude, 49.0);
        assert!(!mapped[0].has_latest);
        assert!(!mapped[0].has_stats);
        assert_eq!(mapped[0].marker_state, "unknown");
        assert_eq!(mapped[0].trend_status, "unknown");
    }

    fn summary(id: &str, lat: f64, lon: f64) -> StationSummary {
        StationSummary {
            id: id.into(),
            name: id.to_uppercase(),
            water: "RIVER".into(),
            km: f64::NAN,
            latitude: lat,
            longitude: lon,
            external_ids: vec![],
        }
    }

    #[test]
    fn nearest_stations_sorts_limits_and_skips_invalid() {
        let stations = vec![
            summary("missing", f64::NAN, f64::NAN),
            summary("out-of-range", 95.0, 8.0),
            summary("far", 50.0, 9.0),
            summary("near", 49.5, 8.5),
            summary("mid", 49.8, 8.7),
            summary("closer", 49.51, 8.51),
        ];
        let ranked = nearest_stations(&stations, 49.5, 8.5, 3);
        assert_eq!(ranked.len(), 3);
        assert_eq!(ranked[0].id, "near");
        assert_eq!(ranked[1].id, "closer");
        assert_eq!(ranked[2].id, "mid");
        assert!(ranked[0].distance_km < ranked[2].distance_km);
        assert_eq!(ranked[0].latitude, 49.5);
        assert!(nearest_stations(&stations, 49.5, 8.5, 0).is_empty());
        assert!(nearest_stations(&stations, f64::NAN, 8.5, 3).is_empty());
        assert!(nearest_stations(&stations, 49.5, 181.0, 3).is_empty());
    }

    #[test]
    fn nearest_stations_dedupes_after_invalid_filtering_and_tie_breaks_by_id() {
        let stations = vec![
            summary("dup", f64::NAN, f64::NAN),
            summary("dup", 49.5, 8.5),
            summary("dup", 49.6, 8.6),
            summary("b", 49.5, 8.5),
            summary("a", 49.5, 8.5),
        ];
        let ranked = nearest_stations(&stations, 49.5, 8.5, 3);
        assert_eq!(ranked.len(), 3);
        // dup's first valid occurrence (49.5,8.5) wins; tie order is a, b, dup.
        assert_eq!(ranked[0].id, "a");
        assert_eq!(ranked[1].id, "b");
        assert_eq!(ranked[2].id, "dup");
        assert_eq!(ranked[2].latitude, 49.5);
        assert!(nearest_stations(&[], 49.5, 8.5, 3).is_empty());
        assert!(nearest_stations(&[summary("lon-invalid", 49.5, 181.0)], 49.5, 8.5, 3).is_empty());

        let case_dupes = vec![
            summary("Rhein-Mannheim", 49.5, 8.5),
            summary("rhein-mannheim", 49.6, 8.6),
        ];
        let ranked = nearest_stations(&case_dupes, 49.5, 8.5, 3);
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].id, "Rhein-Mannheim");
        assert_eq!(ranked[0].latitude, 49.5);
    }

    #[test]
    fn haversine_known_distance_and_clamp_are_sane() {
        let d = haversine_km(49.0, 8.0, 50.0, 8.0);
        assert!((d - 111.19).abs() < 0.5);
        assert_eq!(haversine_km(0.0, 0.0, 0.0, 0.0), 0.0);
        let antipodal = haversine_km(0.0, 0.0, 0.0, 180.0);
        assert!(antipodal.is_finite());
        assert!((antipodal - 20015.1).abs() < 1.0);
        let poles = haversine_km(-90.0, 0.0, 90.0, 0.0);
        assert!(poles.is_finite());
        assert!((poles - 20015.1).abs() < 1.0);
    }

    fn water_station(id: &str, water: &str) -> StationSummary {
        StationSummary {
            id: id.into(),
            name: id.to_uppercase(),
            water: water.into(),
            km: f64::NAN,
            latitude: 0.0,
            longitude: 0.0,
            external_ids: vec![],
        }
    }

    fn favorite_station(id: &str) -> crate::migration::RecentStation {
        crate::migration::RecentStation {
            id: id.into(),
            name: id.to_uppercase(),
            water: String::new(),
        }
    }

    #[test]
    fn distinct_water_names_trims_skips_empty_and_preserves_spelling_order() {
        let catalog = vec![
            water_station("a", " Rhein "),
            water_station("b", "RHEIN"),
            water_station("c", "Rhein"),
            water_station("d", "  "),
            water_station("e", ""),
            water_station("f", "Donau"),
            water_station("g", "donau"),
            water_station("h", "Aare"),
        ];
        assert_eq!(
            distinct_water_names(&catalog),
            vec!["Aare", "Donau", "donau", "RHEIN", "Rhein"]
        );
    }

    #[test]
    fn search_waters_filters_casefold_substring_without_accent_folding() {
        let catalog = vec![
            water_station("strasse", "Straße"),
            water_station("muel", "Mül"),
            water_station("rhein", "Rhein"),
            water_station("rhein-upper", "RHEIN"),
            water_station("neckar", "Neckar"),
            water_station("donau", "Donau"),
        ];
        let favorites: Vec<crate::migration::RecentStation> = vec![];
        let strasse = search_waters(&catalog, &favorites, " STRASSE ", 1, 5);
        assert_eq!(strasse.results, vec!["Straße"]);
        assert!(!strasse.suggestions);
        let rhein = search_waters(&catalog, &favorites, "rhein", 1, 5);
        assert_eq!(rhein.results, vec!["RHEIN", "Rhein"]);
        assert!(!rhein.suggestions);
        assert!(search_waters(&catalog, &favorites, "mul", 1, 5)
            .results
            .is_empty());
        assert_eq!(
            search_waters(&catalog, &favorites, " neck ", 1, 5).results,
            vec!["Neckar"]
        );
        assert!(search_waters(&catalog, &favorites, "no-such-water", 1, 5)
            .results
            .is_empty());
        let rh = search_waters(&catalog, &favorites, " Rh ", 1, 5);
        assert_eq!(rh.results, vec!["RHEIN", "Rhein"]);
        assert!(!rh.suggestions);
        // Qt JS trims U+FEFF but Rust does not; mode comes from Rust itself.
        let bom = search_waters(&catalog, &favorites, "R\u{FEFF}", 1, 5);
        assert!(!bom.suggestions);
        assert!(bom.results.is_empty());
    }

    #[test]
    fn suggested_waters_prioritize_favorites_skip_absent_and_keep_case_distinct() {
        let catalog = vec![
            water_station("s1", "Rhein"),
            water_station("s2", " Rhein "),
            water_station("s3", "RHEIN"),
            water_station("s4", "Elbe"),
            water_station("s5", "Main"),
            water_station("s6", "Donau"),
        ];
        let favorites = vec![
            favorite_station("s1"),
            favorite_station("s1"),
            favorite_station("s2"),
            favorite_station("absent"),
            favorite_station("s3"),
            favorite_station("s4"),
        ];
        let result = search_waters(&catalog, &favorites, " R ", 7, 5);
        assert!(result.suggestions);
        let results = result.results;
        assert_eq!(results.len(), 5);
        assert_eq!(results[0], "Rhein");
        assert_eq!(results[1], "RHEIN");
        assert_eq!(results[2], "Elbe");
        let mut unique = HashSet::new();
        for water in &results {
            assert!(unique.insert(water.clone()));
            assert!(catalog.iter().any(|s| s.water.trim() == water.as_str()));
        }
        let fillers: HashSet<&str> = results[3..].iter().map(String::as_str).collect();
        assert_eq!(fillers, ["Main", "Donau"].into_iter().collect());
    }

    #[test]
    fn suggested_waters_cap_favorites_at_five_in_favorite_order() {
        let waters = ["Neckar", "Elbe", "Main", "Donau", "Rhein", "Weser", "Saale"];
        let catalog: Vec<StationSummary> = waters
            .iter()
            .enumerate()
            .map(|(i, w)| water_station(&format!("s{i}"), w))
            .collect();
        let favorites: Vec<_> = (0..waters.len())
            .map(|i| favorite_station(&format!("s{i}")))
            .collect();
        let result = search_waters(&catalog, &favorites, "", 11, 5);
        assert!(result.suggestions);
        assert_eq!(
            result.results,
            vec!["Neckar", "Elbe", "Main", "Donau", "Rhein"]
        );
    }

    #[test]
    fn suggested_waters_cold_start_are_seeded_no_duplicates_and_deterministic() {
        let catalog = vec![
            water_station("a", "Aare"),
            water_station("b", "Donau"),
            water_station("c", "Elbe"),
            water_station("d", "Main"),
            water_station("e", "Neckar"),
            water_station("f", "Rhein"),
            water_station("g", "Weser"),
        ];
        let favorites: Vec<crate::migration::RecentStation> = vec![];
        let first = search_waters(&catalog, &favorites, "", 42, 5);
        let again = search_waters(&catalog, &favorites, " R ", 42, 5);
        assert!(first.suggestions);
        assert_eq!(first.results.len(), 5);
        assert_eq!(first.results, again.results);
        let mut unique = HashSet::new();
        for water in &first.results {
            assert!(unique.insert(water.clone()));
        }
        let other_seed = search_waters(&catalog, &favorites, "", 43, 5);
        assert_ne!(first.results, other_seed.results);
        assert!(search_waters(&catalog, &favorites, "", 42, 0)
            .results
            .is_empty());
    }

    #[test]
    fn location_fix_classification_handles_tolerance_hint_and_invalid() {
        let now = 1_000_000;
        let start = 990_000;
        assert_eq!(classify_location_fix(start, start, start), "fresh");
        assert_eq!(classify_location_fix(start - 5_000, start, now), "fresh");
        assert_eq!(classify_location_fix(now + 5_000, start, now), "fresh");
        assert_eq!(classify_location_fix(start - 5_001, start, now), "hint");
        assert_eq!(
            classify_location_fix(now - LOCATION_HINT_MAX_AGE_MS, start, now),
            "hint"
        );
        assert_eq!(
            classify_location_fix(now - LOCATION_HINT_MAX_AGE_MS - 1, start, now),
            "invalid"
        );
        assert_eq!(classify_location_fix(now + 5_001, start, now), "invalid");
        assert_eq!(classify_location_fix(0, start, now), "invalid");
        assert_eq!(classify_location_fix(-1, start, now), "invalid");

        assert!(last_known_hint_allowed(now - 300_000, now));
        assert!(!last_known_hint_allowed(now - 300_001, now));
        assert!(!last_known_hint_allowed(now + 1, now));
        assert!(!last_known_hint_allowed(0, now));
        assert!(hint_is_newer(2, 1));
        assert!(!hint_is_newer(1, 1));
    }
}
