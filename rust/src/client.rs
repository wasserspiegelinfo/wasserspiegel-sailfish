//! HTTPS client for the wasserspiegel API (ureq + rustls, blocking calls -
//! the C++ layer is expected to invoke them off the UI thread).
//!
//! Public read endpoints are unauthenticated: this client never sends an
//! Authorization header.

use std::collections::HashSet;
use std::io::Read;
use std::time::Duration;

use crate::domain::{MapOverview, StationMetrics, StationSummary};
use crate::error::{CoreError, CoreResult};
use crate::models::{ApiError, MapOverviewResponse, StationListResponse, StationSummaryResponse};

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
pub const GLOBAL_TIMEOUT: Duration = Duration::from_secs(30);

/// Page size used when fetching the full station catalog (API max is 200).
pub const STATION_PAGE_LIMIT: i64 = 200;

/// Hard cap on response body size - guards against runaway allocations
/// on the memory-constrained mobile target.
const MAX_BODY_BYTES: u64 = 16 * 1024 * 1024;

pub struct Client {
    agent: ureq::Agent,
    api_base: String,
}

impl Client {
    pub fn new(api_base: impl Into<String>) -> CoreResult<Self> {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_global(Some(GLOBAL_TIMEOUT))
            // keep error responses so we can read their JSON envelope
            .http_status_as_error(false)
            // the API base is fixed; unexpected redirects must not be followed
            .max_redirects(0)
            .build();
        Ok(Client {
            agent: config.new_agent(),
            api_base: normalize_base(api_base.into())?,
        })
    }

    pub fn set_config(&mut self, api_base: impl Into<String>) -> CoreResult<()> {
        self.api_base = normalize_base(api_base.into())?;
        Ok(())
    }

    pub fn api_base(&self) -> &str {
        &self.api_base
    }

    /// GET /api/v1/stations - fetches the complete catalog across all
    /// pages. Partial/incomplete results are errors and are never returned.
    pub fn list_stations(&self) -> CoreResult<Vec<StationSummary>> {
        let stations = collect_station_pages(STATION_PAGE_LIMIT, |limit, offset| {
            let url = station_list_url(&self.api_base, limit, offset);
            self.get_json::<StationListResponse>(&url)
        })?;
        Ok(stations.iter().map(StationSummary::from).collect())
    }

    /// Lightweight total station count for connection tests.
    pub fn fetch_station_count(&self) -> CoreResult<i64> {
        let url = station_list_url(&self.api_base, 1, 0);
        let page: StationListResponse = self.get_json(&url)?;
        Ok(page.pagination.total)
    }

    /// GET /api/v1/stations/{id}/summary?period=P10D
    pub fn fetch_station(&self, station_id: &str) -> CoreResult<StationMetrics> {
        let station_id = validate_station_id(station_id)?;
        let url = station_summary_url(&self.api_base, station_id);
        let summary: StationSummaryResponse = self.get_json(&url)?;
        summary.validate_for(station_id)?;
        let now_ms = chrono::Utc::now().timestamp_millis();
        StationMetrics::from_summary(&summary, now_ms)
    }

    /// GET /api/v1/map/overview?period=P90D
    pub fn fetch_map_overview(&self) -> CoreResult<MapOverview> {
        let url = map_overview_url(&self.api_base);
        let response: MapOverviewResponse = self.get_json(&url)?;
        let now_ms = chrono::Utc::now().timestamp_millis();
        MapOverview::from_response(&response, now_ms)
    }

    fn get_json<T: serde::de::DeserializeOwned>(&self, url: &str) -> CoreResult<T> {
        let mut request = self.agent.get(url);
        for (name, value) in public_read_headers() {
            request = request.header(name, &value);
        }
        let resp = request
            .call()
            .map_err(|e| CoreError::Network(format!("{e} for GET {url}")))?;

        let status = resp.status().as_u16();
        let mut body = String::new();
        resp.into_body()
            .into_reader()
            .take(MAX_BODY_BYTES)
            .read_to_string(&mut body)
            .map_err(|e| CoreError::Network(format!("{e} for GET {url}")))?;

        if (300..=399).contains(&status) {
            return Err(CoreError::Redirect(format!("HTTP {status} for GET {url}")));
        }
        if status >= 400 {
            return Err(map_error(status, &body));
        }

        serde_json::from_str(&body).map_err(|e| CoreError::Parse(format!("{e} for GET {url}")))
    }
}

/// Extra headers to add to public read requests. Public endpoints require
/// no authentication; this seam exists so tests can assert no auth header
/// is sent.
fn public_read_headers() -> Vec<(&'static str, String)> {
    Vec::new()
}

fn collect_station_pages<F>(
    page_limit: i64,
    mut fetch_page: F,
) -> CoreResult<Vec<crate::models::Station>>
where
    F: FnMut(i64, i64) -> CoreResult<StationListResponse>,
{
    let page_limit_usize = page_limit.max(1) as usize;
    let mut offset = 0i64;
    let mut pages = 0usize;
    let mut stations: Vec<crate::models::Station> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    loop {
        let response = fetch_page(page_limit, offset)?;
        let total = response.pagination.total;
        if total < 0 {
            return Err(CoreError::IncompleteCatalog(format!(
                "negative catalog total {total}"
            )));
        }
        pages += 1;
        let expected_pages = ((total as usize).div_ceil(page_limit_usize)).max(1);
        let page_cap = expected_pages + 2;
        if pages > page_cap {
            return Err(CoreError::IncompleteCatalog(format!(
                "page cap {page_cap} exceeded while fetching {total} stations"
            )));
        }

        let page_len = response.stations.len();
        let mut new_count = 0usize;
        for station in response.stations {
            if seen.insert(station.id.clone()) {
                stations.push(station);
                new_count += 1;
            }
        }

        if stations.len() as i64 >= total {
            break;
        }
        if page_len == 0 || new_count == 0 {
            return Err(CoreError::IncompleteCatalog(format!(
                "no progress at offset {offset} (have {} of {total})",
                stations.len()
            )));
        }
        if page_len < page_limit_usize {
            return Err(CoreError::IncompleteCatalog(format!(
                "short page at offset {offset} (have {} of {total})",
                stations.len()
            )));
        }
        if pages >= page_cap {
            return Err(CoreError::IncompleteCatalog(format!(
                "page cap {page_cap} reached (have {} of {total})",
                stations.len()
            )));
        }
        offset += page_len as i64;
    }

    Ok(stations)
}

fn station_list_url(api_base: &str, limit: i64, offset: i64) -> String {
    format!("{api_base}/api/v1/stations?limit={limit}&offset={offset}")
}

fn station_summary_url(api_base: &str, station_id: &str) -> String {
    format!("{api_base}/api/v1/stations/{station_id}/summary?period=P10D")
}

fn map_overview_url(api_base: &str) -> String {
    format!("{api_base}/api/v1/map/overview?period=P90D")
}

/// Map an HTTP error response into a stable error category. Uses the
/// status code and, for 404, distinguishes a genuine missing station from
/// a missing route caused by a wrong base URL.
pub(crate) fn map_error(status: u16, body: &str) -> CoreError {
    let api_msg = serde_json::from_str::<ApiError>(body)
        .ok()
        .filter(|e| !e.error.is_empty())
        .map(|e| e.error);

    if (300..=399).contains(&status) {
        return CoreError::Redirect(format!("HTTP {status}"));
    }

    match status {
        400 => CoreError::InvalidRequest(api_msg.unwrap_or_else(|| format!("HTTP {status}"))),
        401 | 403 => CoreError::Auth(api_msg.unwrap_or_else(|| format!("HTTP {status}"))),
        404 => {
            let msg = api_msg.unwrap_or_else(|| format!("HTTP {status}"));
            let lower = msg.to_ascii_lowercase();
            if lower.contains("route not found") {
                CoreError::Config(format!(
                    "API route not found - check the API base URL ({msg})"
                ))
            } else if lower.contains("station not found") {
                CoreError::StationNotFound(msg)
            } else {
                CoreError::Server(status, msg)
            }
        }
        429 => CoreError::RateLimited(api_msg.unwrap_or_else(|| format!("HTTP {status}"))),
        _ => CoreError::Server(status, api_msg.unwrap_or_else(|| format!("HTTP {status}"))),
    }
}

/// Station ids are backend slugs; anything that could alter the URL path
/// (separators, query or fragment characters) is rejected outright.
pub fn is_valid_station_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn validate_station_id(id: &str) -> CoreResult<&str> {
    if is_valid_station_id(id) {
        Ok(id)
    } else {
        Err(CoreError::Config(format!("invalid station id: {id:?}")))
    }
}

fn normalize_base(base: String) -> CoreResult<String> {
    let mut trimmed = base.trim().trim_end_matches('/').to_string();
    if let Some(stripped) = trimmed.strip_suffix("/api/v1") {
        trimmed = stripped.trim_end_matches('/').to_string();
    }
    if trimmed.is_empty() {
        return Err(CoreError::Config("API base URL is empty".into()));
    }
    if !trimmed.starts_with("https://") || trimmed.len() <= "https://".len() {
        return Err(CoreError::Config(format!(
            "API base URL must be a valid https:// URL: {trimmed}"
        )));
    }
    Ok(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ExternalId, Location, Pagination, Station};

    fn station(id: &str) -> Station {
        Station {
            id: id.to_string(),
            name: id.to_uppercase(),
            water: "RIVER".into(),
            location: Location::default(),
            external_ids: vec![ExternalId {
                name: "pegelonline".into(),
                id: format!("uuid-{id}"),
            }],
            upstream_same_water_station_id: None,
            downstream_same_water_station_id: None,
        }
    }

    fn page(ids: &[&str], offset: i64, total: i64) -> StationListResponse {
        StationListResponse {
            stations: ids.iter().map(|id| station(id)).collect(),
            pagination: Pagination {
                limit: STATION_PAGE_LIMIT,
                offset,
                total,
            },
        }
    }

    #[test]
    fn base_url_normalization() {
        assert_eq!(
            normalize_base("https://x.example/".into()).unwrap(),
            "https://x.example"
        );
        assert_eq!(
            normalize_base("https://x.example/api/v1/".into()).unwrap(),
            "https://x.example"
        );
        assert_eq!(
            normalize_base(" https://x.example/api/v1 ".into()).unwrap(),
            "https://x.example"
        );
        assert!(normalize_base("".into()).is_err());
        assert!(normalize_base("x.example".into()).is_err());
        assert!(normalize_base("http://x.example".into()).is_err());
        assert!(normalize_base("https://".into()).is_err());
    }

    #[test]
    fn station_id_validation_accepts_slugs_and_uuid_syntax() {
        assert_eq!(
            validate_station_id("rhein-mannheim").unwrap(),
            "rhein-mannheim"
        );
        assert_eq!(
            validate_station_id("57090802-c51a-4d09-8340-b4453cd0e1f5").unwrap(),
            "57090802-c51a-4d09-8340-b4453cd0e1f5"
        );
        assert!(validate_station_id("").is_err());
        assert!(validate_station_id("../admin").is_err());
        assert!(validate_station_id("a?b").is_err());
        assert!(validate_station_id("a#b").is_err());
        assert!(validate_station_id("a b").is_err());
        let long = "a".repeat(129);
        assert!(validate_station_id(&long).is_err());
        let ok = "a".repeat(128);
        assert!(validate_station_id(&ok).is_ok());
    }

    #[test]
    fn public_read_requests_add_no_auth_headers() {
        assert!(public_read_headers().is_empty());
    }

    #[test]
    fn url_builders_use_v1_routes() {
        let base = "https://api.wasserspiegel.info";
        assert_eq!(
            station_list_url(base, 200, 400),
            "https://api.wasserspiegel.info/api/v1/stations?limit=200&offset=400"
        );
        assert_eq!(
            station_summary_url(base, "rhein-mannheim"),
            "https://api.wasserspiegel.info/api/v1/stations/rhein-mannheim/summary?period=P10D"
        );
        assert_eq!(
            map_overview_url(base),
            "https://api.wasserspiegel.info/api/v1/map/overview?period=P90D"
        );
    }

    #[test]
    fn transport_uses_bounded_timeouts() {
        assert_eq!(CONNECT_TIMEOUT, Duration::from_secs(15));
        assert_eq!(GLOBAL_TIMEOUT, Duration::from_secs(30));
        assert!(GLOBAL_TIMEOUT > CONNECT_TIMEOUT);
    }

    #[test]
    fn maps_error_statuses_and_envelopes() {
        assert!(matches!(
            map_error(404, r#"{"error":"station not found: x"}"#),
            CoreError::StationNotFound(_)
        ));
        assert!(matches!(
            map_error(404, r#"{"error":"route not found"}"#),
            CoreError::Config(_)
        ));
        assert!(matches!(
            map_error(400, r#"{"error":"bad"}"#),
            CoreError::InvalidRequest(_)
        ));
        assert!(matches!(
            map_error(401, r#"{"error":"no"}"#),
            CoreError::Auth(_)
        ));
        assert!(matches!(map_error(403, ""), CoreError::Auth(_)));
        assert!(matches!(
            map_error(429, r#"{"error":"slow down"}"#),
            CoreError::RateLimited(_)
        ));
        assert!(matches!(
            map_error(500, r#"{"error":"oops"}"#),
            CoreError::Server(500, _)
        ));
        assert!(matches!(
            map_error(404, "not json"),
            CoreError::Server(404, _)
        ));
        assert!(matches!(map_error(302, ""), CoreError::Redirect(_)));
    }

    #[test]
    fn pagination_collects_all_pages() {
        let calls = std::cell::RefCell::new(Vec::new());
        let stations = collect_station_pages(2, |limit, offset| {
            calls.borrow_mut().push((limit, offset));
            Ok(match offset {
                0 => page(&["a", "b"], 0, 5),
                2 => page(&["c", "d"], 2, 5),
                _ => page(&["e"], 4, 5),
            })
        })
        .unwrap();
        assert_eq!(stations.len(), 5);
        assert_eq!(calls.borrow().as_slice(), &[(2, 0), (2, 2), (2, 4)]);
    }

    #[test]
    fn pagination_empty_catalog() {
        let stations = collect_station_pages(2, |_, _| Ok(page(&[], 0, 0))).unwrap();
        assert!(stations.is_empty());
    }

    #[test]
    fn pagination_rejects_short_page_before_total() {
        let err = collect_station_pages(2, |_, _| Ok(page(&["a", "b"], 0, 5))).unwrap_err();
        assert!(matches!(err, CoreError::IncompleteCatalog(_)));
    }

    #[test]
    fn pagination_rejects_mid_page_error() {
        let err = collect_station_pages(2, |_, offset| {
            if offset == 0 {
                Ok(page(&["a", "b"], 0, 5))
            } else {
                Err(CoreError::RateLimited("slow".into()))
            }
        })
        .unwrap_err();
        assert!(matches!(err, CoreError::RateLimited(_)));
    }

    #[test]
    fn pagination_rejects_no_progress_and_duplicates() {
        // No-progress duplicate page before total is reached.
        let err = collect_station_pages(2, |_, offset| {
            if offset == 0 {
                Ok(page(&["a", "b"], 0, 3))
            } else {
                Ok(page(&["a", "b"], 2, 3))
            }
        })
        .unwrap_err();
        assert!(matches!(err, CoreError::IncompleteCatalog(_)));

        // Duplicate-only page when a full-size page is expected.
        let mut pages = 0;
        let err = collect_station_pages(2, |_, _| {
            pages += 1;
            if pages == 1 {
                let mut p = page(&[], 0, 5);
                p.stations = (0..2).map(|i| station(&format!("s{i}"))).collect();
                Ok(p)
            } else {
                Ok(page(&["s0"], 200, 5))
            }
        })
        .unwrap_err();
        assert!(matches!(err, CoreError::IncompleteCatalog(_)));
    }

    #[test]
    fn pagination_rejects_page_cap_when_total_never_reached() {
        // limit 2, total 10 => page cap = ceil(10 / 2) + 2 = 7.
        // Every full page has one duplicate + one new ID: progress is made,
        // but unique count cannot reach total before the cap is exhausted.
        let mut page_index = 0usize;
        let err = collect_station_pages(2, |_, offset| {
            let index = page_index;
            page_index += 1;
            let mut p = page(&[], offset, 10);
            p.stations = vec![station("a"), station(&format!("new-{index}"))];
            Ok(p)
        })
        .unwrap_err();
        assert!(matches!(
            err,
            CoreError::IncompleteCatalog(ref message) if message.contains("page cap")
        ));
        assert_eq!(page_index, 7);
    }

    #[test]
    fn pagination_rejects_negative_total() {
        let err = collect_station_pages(2, |_, _| Ok(page(&[], 0, -1))).unwrap_err();
        assert!(matches!(err, CoreError::IncompleteCatalog(_)));
    }
}
