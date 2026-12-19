# Design

## Context

See `proposal.md` for motivation. The app is split into a Rust core (`rust/`) exposed through a `cxx` bridge to a thin C++ `AppController`, with QML pages on top. The current core has models for the legacy Spin API (`StationDetailResponse` with `station.uuid/longname`, `water_level.measurements`, `latest`, `trend`, `unit`), a blocking `ureq` client with bearer auth, a JSON file cache (`stations.json`, `station_<id>.json`), and graph/search helpers. `AppController` persists `api/base`, `api/token`, `station/id|name|water`, `stations/recent`, and `graph/periodHours` via QSettings. Station IDs were PegelOnline UUIDs.

The new `wasserspiegel-api` public read contract (source: `../wasserspiegel-api`, verified against the live service):

- Unauthenticated HTTPS endpoints under `/api/v1`.
- `GET /api/v1/stations?q=&limit=50&offset=0` returns `{stations: Station[], pagination: {limit, offset, total}}`; `limit` is 1–200, and the live service currently reports `total: 788` (four pages at `limit=200`). `Station` is `{id, name, water, location: {km, latitude, longitude}, external_ids: [{name, id}]}` with nullable location values and slug IDs such as `rhein-mannheim`; live `external_ids` contains `[{"name":"pegelonline","id":"<uuid>"}]`. The API `q` filter searches case-folded name and ID only (not river), so client-side search over the full catalog is retained to preserve river search and offline behavior. The list endpoint does not filter inactive stations and does not expose an `is_active` field, so deactivated stations may appear with no observations (`latest: null`).
- `GET /api/v1/stations/{id}/summary?period=P10D` returns `{station, water_level: {station_id, period, start, end, unit: "cm", latest: {timestamp, value, unit} | null, trend: {p1d?, p3d?, p7d?}, observations: [{timestamp, value, unit}]}}`. Trend objects carry API-computed deltas (`value` = latest minus mean of the UTC calendar day N days earlier) and day bounds. A legacy UUID passed to summary returns 404. Timestamps are RFC 3339 UTC (`Z`).
- Errors are JSON `{"error": "..."}` with 400, 404, 429 (public rate limit), 500, 502, 504. Backend messages distinguish `station not found: {id}` from `route not found` on unknown routes (for example a base URL ending in `/api/v1`). Admin endpoints require `API_KEY`; the app does not call them.
- The app targets Sailfish OS/Harbour with `ureq` + rustls; the Rust core is cross-built in the SDK engine, so dependencies should stay minimal.

## Goals / Non-Goals

**Goals:**
- Switch the Rust core and C++ bridge to the new `/api/v1` public API with default base `https://api.wasserspiegel.info`.
- Remove bearer-token configuration and requests while keeping HTTPS-only/no-redirect/timeout safety.
- Preserve existing UX: cached station catalog, name/river/ID search, recent stations, dashboard latest/trends, 24 h/3 d/10 d graph, cover, and offline fallback.
- Handle slug ID migration, nullable data, and error classes cleanly, with testable offline fixtures, pure Rust migration logic, and a live smoke test.

**Non-Goals:**
- Changing backend endpoints, adding admin/TRMNL features, or adding GPS position acquisition.
- Server-side station search/pagination UI (the app still loads the full catalog and filters locally).
- Historical cache migration from the old API payloads; incompatible cache files are ignored and removed.
- Replacing QSettings or the QML/C++ architecture.

## Decisions

### Rust models mirror the v1 API; NaN is an in-memory sentinel only
Replace legacy models with `Station`, `Location`, `ExternalId`, `Pagination`, `StationListResponse`, `StationSummaryResponse`, `WaterLevelSummary`, `Trend`, `Trends`, and `ObservationItem` matching the JSON above. Deserialize timestamps with the existing RFC 3339 parser to epoch milliseconds; parse trend `start_at`/`end_at` leniently (`#[serde(default)]`), and treat a missing `observations` field as empty. Keep `ApiError { error }`.

Domain/FFI structs keep their current shape to limit C++/QML churn, using `f64::NAN` as the "missing" value in memory for nullable fields (`km`, `latitude`, `longitude`, missing `latest` value, missing trends). Existing QML already guards deltas with `isNaN` and `km > 0`; `nearest_station` must skip stations with non-finite coordinates rather than checking `0,0`. Document this sentinel in Rust and test that `null` maps to `NaN` and never to `0`. Cache serialization MUST NOT serialize NaN directly: v2 cache structs store nullable values as `Option<f64>` and convert to/from NaN at load/store boundaries (see cache decision).

`StationMetrics` maps:
- station metadata from `summary.station` (`id`, `name`, `water`, `location`);
- `current_level` from `water_level.latest.value` or `NaN`; `current_timestamp_ms` from `latest.timestamp` or `0`; a separate `measured_at_ms` (exposed as `measuredAtMs` in C++) carries the measurement timestamp so QML's "Last measurement" label does not confuse it with fetch time;
- `change_1day/3day/7day` from `trend.p1d/p3d/p7d.value` or `NaN` (display only; never recompute);
- `unit` from `water_level.unit` (defaulting to `cm` only if empty);
- `history` from `water_level.observations`, chronological epoch-ms points;
- `fetched_at_ms` remains the fetch time used for cache/offline display.

### Client transport, strict pagination, and stable error kinds
`Client` becomes authless: `Client::new(api_base)` / `set_config(api_base)` no longer carry a token, `get_json` never sends `Authorization`, and the existing HTTPS-only, `max_redirects(0)`, connect/global timeout, body-size cap, and station-ID path validation remain. Base normalization trims trailing slashes and a trailing `/api/v1` path so a user entering the API root with `/api/v1` does not duplicate the prefix; a 3xx response is mapped explicitly to an unexpected-redirect error rather than falling through to a parse error. Station ID validation accepts slug characters (`ASCII alphanumeric`, `-`, `_`) up to 128 chars and rejects separators/query/fragment/whitespace. UUID-shaped strings pass syntax validation but are classified as legacy by migration logic using the `8-4-4-4-12` hex pattern.

`list_stations` loops over `GET /api/v1/stations?limit=200&offset=N`, deduplicating by station ID, until unique stations reach `pagination.total`, a complete final short page brings the count to total, or a bounded page cap (`ceil(total/200)+2`) is reached. An empty or short page before reaching total, no progress, page-cap exhaustion, or any mid-pagination 429/5xx/network error returns an incomplete-catalog error; the app never caches or exposes a partial list over a complete one. `fetch_station(id)` calls `GET /api/v1/stations/{id}/summary?period=P10D`. Add `fetch_station_count()` (`limit=1` returning `pagination.total`) for the Settings connection test.

Error mapping uses the HTTP status plus envelope checks: 404 with a station-not-found envelope -> `StationNotFound`; 404 with a `route not found` envelope (wrong base URL) -> `Config`/invalid-route; 401/403 -> `Auth`; 400 -> `InvalidRequest`; 429 -> `RateLimited`; other statuses -> `Server(status, message)`; network/parse/cache errors stay distinct. Every `CoreError` exposes a stable kind across the FFI bridge (for example a machine-readable prefix plus an FFI `error_kind` helper) so C++ classifies errors by kind, never by matching human-readable text; C++ strips/ignores the prefix for display. This prevents a 400 or invalid station ID from falsely triggering the configuration banner and lets C++ react only to `StationNotFound` for selection clearing.

### Test seams for an HTTPS-only client
Because offline tests cannot spin up a plain-HTTP local server against an HTTPS-only client, the client is split into pure testable pieces: `map_error(status, body)`, URL builders for station pages and summary, a request builder that proves no auth header is added, and a page-fetch abstraction/closure so pagination logic can be tested with a fake page source (multi-page, short final page, mid-pagination error, duplicate IDs, page cap). Redirect/base/ID validation and fixture parsing are unit/fixture tests; real network behavior is covered only by the ignored live smoke test. The C++ bridge smoke test covers the generated header/signature changes.

### Cache versioning, nullable values, and legacy cleanup
The v2 cache stores new-format payloads under a versioned location/filename prefix (for example `v2/stations.json` and `v2/station_<id>.json`) or a versioned envelope. Station summaries cache nullable fields as `Option<f64>` (converted to/from NaN only at boundaries) and include `fetched_at_ms` and `measured_at_ms`; station catalog entries include `external_ids` and the cache envelope's `fetched_at_ms` for staleness checks. On startup the cache best-effort deletes legacy `stations.json` and `station_*.json` files; legacy files are never read. Corrupt v2 files return recoverable cache/not-found errors so live fetches still work.

### Settings migration, default URL, and override semantics
`wasserspiegel.pro` defines `WASSERSPIEGEL_DEFAULT_API_BASE` from `WASSERSPIEGEL_API` when provided, otherwise defaults to `https://api.wasserspiegel.info`; remove `WASSERSPIEGEL_DEFAULT_API_TOKEN` and all token macros/forwarding. `AppController` uses a new settings key (`api/url`) and on startup removes legacy `api/base` and `api/token`. The override is persisted only when it is a valid non-empty HTTPS URL different from the compiled default; saving an empty value or the default removes the override so future default changes still reach users. An invalid stored override at startup falls back to the default URL, clears/ignores the override, and surfaces a visible configuration notice. Applying settings validates the URL and only then replaces the working client; if validation or connection test fails, the previous working client and configuration remain active and the invalid override is not saved. `configured` is non-empty URL; `needsConfig` is reserved for invalid URL configuration issues. `SettingsPage.qml` removes the token field, updates the placeholder/help text, and allows clearing the field to reset to the default.

### Legacy station ID migration as a pure Rust state machine
Add `migrate_selection(saved_id, recents, catalog) -> Resolved | Unresolved | Pending` in Rust (unit-tested), with C++ only applying the result. Detection uses the UUID pattern; resolution matches `external_ids` preferring provider `pegelonline`, otherwise any matching provider. While a legacy selection is `Pending`, the app MUST NOT load cached summary or call the summary endpoint with the UUID; it waits for the cached catalog (synchronously) or the async catalog fetch. Recent entries with unresolved legacy UUIDs are hidden/disabled in the picker and never trigger summary requests. On `Resolved`, persist the new slug `id`/`name`/`water`, rewrite recent entries (dropping unresolved UUIDs), then load cache and refresh. On `Unresolved`, clear `station/*` settings, show demo data with `hasStation=false`, and surface a `stationMissing` notice/banner that opens the picker. A summary 404 clears the selection only for the `StationNotFound` kind; a `route not found` 404 is shown as a configuration/API-URL error and keeps the selection.

### AppController and QML flows
- Station catalog: use cached catalog immediately; if the cache envelope is older than 24 hours, trigger a background refresh without clearing the displayed list. `reloadStations()` forces a full fetch and, like the existing loader, re-runs the current search and any pending nearest-station request on completion. Cache writes happen only after a complete successful paginated load.
- Dashboard: `selectStation` resets all station display fields to unavailable/empty (`NaN`, empty history, zeroed timestamps/coords) so loading never shows `0 cm` or the previous station's metadata. Add `measuredAtMs` property and use it for the "Last measurement" label while `lastUpdatedMs`/fetch time remains for offline indicators. `latest`/`trend` drive existing level/delta labels (`NaN` renders `-`), `observations` feed existing graph slicing/downsampling for 24 h/3 d/10 d, and the cover reads `currentLevel`, `change1Day`, and `fromCache`. When selection is cleared as missing, dashboard shows demo/sample data with the station-missing banner and cover shows the non-station placeholder.
- Settings/connection test: test against the count endpoint without replacing the working client on failure; report total station count on success and refresh the dashboard if a station is selected. Update the Dashboard `needsConfig` banner text to reference an invalid/unreachable API URL (not configuration/credentials).
- Picker reload action calls `reloadStations()` while search remains local over the cached catalog. Update About/data-source copy if needed; keep PEGELONLINE attribution because the backend still sources that data. Add German translations for all new/changed strings in `translations/harbour-wasserspiegel-de.ts` (not only `lupdate` placeholders).

### Build, tests, and documentation
Update `rust/tests/fixtures` with v1 station list, summary, and error fixtures (including `route not found` vs `station not found`) and rewrite `api_fixtures.rs` tests for parsing, nullable locations, missing latest/trends/observations, lenient trend bounds, slug/legacy validation, error classification, cache version behavior/option round-trip/external IDs, pagination pure seams, and migration state machine. Update `rust/tests/live_smoke.rs` to use only `WASSERSPIEGEL_API` (or default new URL) and token-free requests, covering paginated station list, Mannheim/Rhein summary fetch, unknown station 404 vs route-not-found behavior, and null-data tolerance; remove the obsolete auth test. Update `rust/smoke/bridge_smoke.cpp` for the new FFI signatures/env. Update `wasserspiegel.pro`, `src/appcontroller.cpp` defaults, `Taskfile.yml` (`test:live`, `smoke` preconditions and descriptions without `WASSERSPIEGEL_TOKEN`), `rust/engine-setup.sh` forwarding, `env.example`, and `README.md` (architecture, endpoints, URL/override semantics, no-token config, legacy migration, cache v2/cleanup, inactive stations note, re-running engine setup, troubleshooting). Keep `task test` fully offline.

### Alternatives considered
- **Use server-side `q` search directly in the picker**: rejected because the API search does not include river and would break offline search and the existing "Mannheim Rhein" UX; paginating the full catalog is small (~4 requests at limit 200, cached).
- **Keep optional bearer token**: rejected because public reads are unauthenticated and retaining a token field would mislead users and preserve legacy config; only admin endpoints need `API_KEY`, which the app never calls.
- **Resolve old UUIDs only via 404 fallback**: rejected because the new API exposes `external_ids`, allowing seamless migration for existing users; fallback still handles missing/offline cases.
- **Keep legacy cache filenames with tolerant parsing**: rejected because old cached IDs/UUIDs and raw payloads could produce stale or misleading data; versioned cache paths are simpler and safer.
- **Put legacy migration decisions in C++**: rejected because C++ has no host test harness; a pure Rust state machine is unit-testable offline.

## Risks / Trade-offs

- **Full catalog pagination requests**: 4 sequential pages at `limit=200` per refresh; public rate limit is 100 RPM per IP → cached after first load and only refreshed explicitly or when older than 24 h; sequential requests avoid bursts and 429s. Catalogs changing mid-pagination are detected as incomplete errors rather than silently cached.
- **Existing users with saved UUID selection**: requires station catalog to resolve; offline upgrades keep the legacy selection without requesting summary until a catalog load, and unresolvable IDs are cleared with a visible prompt rather than repeated 404s or clearing on a route-not-found error.
- **Nullable location/trend values across FFI and cache**: NaN is only an in-memory sentinel and must be converted to `Option` in cache structs; tests cover null mapping, offline cache round-trip, and `nearest_station` skips invalid coordinates.
- **API availability/rate limits**: the app now depends on `https://api.wasserspiegel.info`; handle 429/5xx/incomplete-catalog errors with readable errors and keep cached data available offline.
- **Legacy settings/caches**: removing old settings keys, overrides, and legacy cache files prevents mixed old/new data, but users lose custom old API URL overrides and must re-enter any custom new URL; documented in README/upgrade notes.
- **Inactive stations in list**: the backend list may include deactivated stations with no observations; UI shows unavailable placeholders and README documents this backend behavior.
- **Rollback limitation**: reverting to the old app requires the legacy Spin backend to still be available and the old API token/URL to be reconfigured; the migrated app deletes legacy `api/token` and may have removed legacy cache files. Coordinate rollback with backend retirement.

## Migration Plan

1. Implement Rust v1 models/domain/client/FFI signatures, pure test seams, migration state machine, cache v2, fixtures/unit tests, and bridge smoke updates.
2. Update `AppController`, QML settings/dashboard/picker/cover, translations, and legacy selection/settings flows; verify host tests and app build.
3. Update build defaults (`wasserspiegel.pro`), engine setup, Taskfile, `env.example`, and README; on existing SDK engines re-run `task engine:setup` or `sfdk engine set environment.forward=WASSERSPIEGEL_API` since token forwarding was removed.
4. Build the app with `task build` (clean git tree needed for `--prepare`), run `task test` offline and `task test:live`/`task smoke` against `https://api.wasserspiegel.info`, then deploy to a phone and verify:
   - fresh install uses the new default URL without token;
   - station picker lists/searches stations from `/api/v1/stations` (including pagination and stale-cache refresh);
   - selecting a station loads `/api/v1/stations/{slug}/summary?period=P10D` and renders latest/measurement timestamp/trends/graph/cover;
   - an upgraded install migrates a saved UUID to its slug or prompts to pick a station without sending the UUID to summary;
   - offline launch uses cached v2 data (including missing values/external IDs) and shows the offline indicator;
   - Settings default/override/reset/test works without a token, invalid URLs keep the previous working client, and a wrong base URL route 404 does not clear the selection.
5. Rollback before consumer cutover: while the Spin backend remains available, rebuild/redeploy the previous app build and reconfigure the old URL/token; the migrated app clears legacy token/settings and legacy cache files and does not mutate backend data.
