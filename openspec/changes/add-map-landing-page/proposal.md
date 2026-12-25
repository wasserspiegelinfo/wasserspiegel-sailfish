# Proposal

## Why

The app currently opens on a demo-data dashboard and station discovery only works through text search, so users cannot see where rivers and stations are or which areas are rising or falling. The backend now exposes `GET /api/v1/map/overview` (released in `wasserspiegel-api` v0.2.0) with all stations' latest values, trends, and status classifications in one compact response, so the Sailfish app can make a geographic map its primary landing screen without per-station requests.

## What Changes

- **BREAKING (launch behavior)**: Make `MapPage` the root landing page on every launch instead of the demo-data `DashboardPage`. `DashboardPage` becomes a detail page pushed only after selecting a station; no-station and cleared-selection states show the map's pick-station hint instead of sample data.
- Add an offline vector map of Germany with simplified major river lines (bundled public-domain-derived geometry, rendered with QML Canvas/custom items, no QtLocation or online tiles) and station markers for all overview stations with valid coordinates. Stations without coordinates are omitted from the map but remain searchable.
- Add Rust-core support for `GET /api/v1/map/overview?period=P90D`: typed models, domain/FFI mapping, stable error classification, and a versioned overview cache with a 1-hour freshness window, cached-first display, manual pull-down refresh, and no partial-cache overwrites.
- Render map marker colors and a legend from the API's `trend_status` only (`rising`, `falling`, `stable`, `unknown`) using a color-blind-safe palette plus non-color cues (arrows/symbols and labels). Do not claim shippability; omit the "not shippable" category until an authoritative source exists.
- Add a selected-station preview card showing name, river, latest level/unit/datum where known, 24 h delta, `trend_status`, reference `level_status`, 90-day `range_status`, measurement time, and stale/no-data state. Tapping a marker previews it; "Open details" commits the selection (saved last station and recents) and opens `DashboardPage`.
- Add a persistent quick-access strip for recent/last stations (deduplicated, existing cap of three) with a primary tap opening the dashboard and a separate locate action centering/highlighting the station on the map; hide the strip when empty.
- Add a PullDownMenu "Nearest station" action that finds the single closest geolocated station to the current map center using the existing haversine logic, centers/highlights it, and shows its distance in the card. GPS/location acquisition stays out of this change (issue #4).
- Reuse the existing `StationPickerPage` for search and recent-station selection via a map search action/menu. Preserve the map viewport and selected preview when navigating to the dashboard and back; keep the Germany overview on launch without auto-zoom.
- Handle loading, offline/cached, stale/freshness, error/retry, empty-catalog, missing-coordinate, stale/no-data, and unavailable-overview states. If the overview endpoint is unavailable, keep cached overview or fall back to cached station-catalog markers with neutral/unknown status and show an actionable notice.
- Update QML packaging/build metadata, German translations, user-facing copy, README, and offline/live/device verification.

## Capabilities

### New Capabilities

- `map-landing-page`: Root map landing behavior: offline Germany/river vector rendering, station marker and trend-status legend, selected-station preview card, recents quick-access strip, map-center nearest action, map/dashboard navigation and state preservation, accessibility, and map error/offline/loading states.

### Modified Capabilities

- `api-client`: Add fetching and mapping of `/api/v1/map/overview?period=P90D`, request/response validation, error-kind propagation, and versioned overview cache with freshness and offline fallback semantics.
- `water-level-dashboard`: Update launch and cleared-selection behavior because the map replaces the demo-data landing screen; the dashboard remains the detail page for a selected station and the cover keeps its no-station placeholder.

## Impact

- **Code**: `rust/src/{models,domain,client,cache,error,lib}.rs`, new fixtures/tests and bridge smoke updates; `src/appcontroller.{h,cpp}`; new map QML page/components and bundled geometry data; `qml/harbour-wasserspiegel.qml`, `qml/pages/{DashboardPage,StationPickerPage,AboutPage,LogsPage}.qml`, cover; `wasserspiegel.pro`, RPM file list as needed; `translations/harbour-wasserspiegel-de.ts`; `README.md`.
- **API dependency**: Uses the existing public `https://api.wasserspiegel.info/api/v1/map/overview?period=P90D` endpoint (`wasserspiegel-api` v0.2.0); no backend changes are required. All requests stay HTTPS-only and unauthenticated.
- **Data/assets**: Adds bundled simplified Germany outline and river geometry with attribution/license notes; no online map tiles or QtLocation dependency.
- **Users**: Launch opens the map instead of demo data; first-time users see a map + pick-station/search prompt; existing saved station and recents are reused by the quick-access strip and selection flows.
- **Out of scope**: Favorites/star toggles (deferred to a follow-up), GPS/location acquisition and `Location` permission (issue #4), authoritative shippability/navigation status, colored river segments or station-to-river geometry mapping, public web landing page, and backend changes.
