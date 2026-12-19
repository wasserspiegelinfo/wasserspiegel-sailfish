# Proposal

## Why

The Sailfish app still talks to the retired Fermyon Spin backend (`/stations`, `/stations/{uuid}`), which required a bearer token and returned raw PegelOnline UUIDs and measurements. The backend has been replaced by the Rust/Axum `wasserspiegel-api` hosted at `https://api.wasserspiegel.info`, whose public `/api/v1` endpoints need no authentication, use stable slug station IDs, paginate station listings, and expose station summaries with normalized timestamps and trend data. Without migration the app cannot load stations or dashboards from the new service.

## What Changes

- Point the Rust core client at the new API base `https://api.wasserspiegel.info` by default and make the base URL an optional runtime override; remove the bearer token from requests, build defaults, settings, and the Settings UI because public read endpoints are unauthenticated.
- **BREAKING**: Replace legacy response models and endpoints with `/api/v1`:
  - `GET /api/v1/stations?limit=200&offset=…` paginated station catalog, transformed into the app's station model with nested nullable `location` fields and `external_ids`.
  - `GET /api/v1/stations/{id}/summary?period=P10D` for the dashboard's latest level, 1d/3d/7d trends, and observation history.
- **BREAKING**: Station identifiers change from PegelOnline UUIDs to backend slug IDs (for example `rhein-mannheim`). Validate the new ID format, migrate the persisted selection by resolving the legacy UUID through `external_ids` in the station list, and clear/redirect the selection to the station picker when no match exists.
- Update station discovery to fetch the full catalog across pages (preserving client-side name/river/ID search and recent stations) and keep offline caching working with cache compatibility/versioning so legacy payloads are safely ignored.
- Update dashboard mapping for the new summary shape (`station`, `water_level.latest`, optional `trend.p1d/p3d/p7d`, `observations`, `unit: "cm"`), nullable locations, and missing latest/trend values.
- Update error handling for new status semantics (JSON `{"error": "..."}` with 404 for unknown stations, 429 rate limits, 400/5xx), and update the connection test to validate against the unauthenticated station endpoint.
- Migrate persisted settings so legacy Fermyon API URLs/tokens do not override the new default, and update QML placeholder/copy, FFI surface, fixtures, unit/fixture/live tests, bridge smoke test, build defaults, Taskfile/env docs, and README.

## Capabilities

### New Capabilities

- `api-client`: Rust core client contract for the wasserspiegel-api `/api/v1` public API, including paginated station fetching, summary/observation parsing, authless HTTPS requests, error mapping, and legacy-safe caching.
- `station-catalog`: Station list loading, client-side search over name/river/ID, recent stations, and migration of legacy UUID station selections to slug IDs.
- `water-level-dashboard`: Dashboard data mapping and display from station summaries: latest level, trends, history graph periods, cover data, offline fallback, and missing-data handling.
- `app-configuration`: Default API URL, optional URL override without a token, persisted settings migration, config/error banners, and connection testing.

### Modified Capabilities

- None (this repository has no existing OpenSpec capability specs).

## Impact

- Code: `rust/src/{models,domain,client,cache,lib,error}.rs`, `src/appcontroller.{h,cpp}`, `qml/pages/{DashboardPage,StationPickerPage,SettingsPage,AboutPage}.qml`, `qml/cover/CoverPage.qml`, `wasserspiegel.pro`, `Taskfile.yml`, `env.example`, `README.md`, `rust/tests/*`, `rust/smoke/bridge_smoke.cpp`.
- External systems: migrates from the Fermyon Spin API (`https://wasserspiegel-hnhptksa.fermyon.app`) to the Rust API (`https://api.wasserspiegel.info`); admin sync/collect endpoints of the backend are not used by the app.
- Users: existing installs must migrate their saved station/API settings; a previously selected UUID station maps to its new slug automatically or prompts for station selection. The bearer token is no longer needed and is ignored/cleared.
- Out of scope: backend changes in `../wasserspiegel-api`, TRMNL UI/cron migration in `../wasserspiegel`, GPS position acquisition, and new UI features beyond adapting existing screens to the new API.
