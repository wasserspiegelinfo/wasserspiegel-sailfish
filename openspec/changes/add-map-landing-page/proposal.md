# Proposal

## Why

The app currently opens on a demo-data dashboard and station discovery only works through text search, so users cannot see where rivers and stations are or which areas are rising or falling. The backend exposes `GET /api/v1/map/overview` with all stations' latest values, trends, and status classifications in one compact response (live service verified at v0.3.0), so the Sailfish app can make a geographic map its primary landing screen without per-station requests.

## What Changes

- **BREAKING (launch behavior)**: Make `MapPage` the root landing page on every launch instead of the demo-data `DashboardPage`. `DashboardPage` becomes a detail page pushed only after selecting a station; no-station and cleared-selection states show the map's pick-station hint instead of sample data. Remove the legacy demo-data path (`applyDemoData`, sample-data labels) so synthetic readings cannot reappear.
- Add an offline vector map of Germany with simplified major river lines and subtle city labels (bundled public-domain/ODbL-derived geometry, rendered with QML Canvas/custom items, no QtLocation or online tiles) and station markers for all overview stations with valid coordinates. Stations without coordinates are omitted from the map but remain searchable.
- Add Rust-core support for `GET /api/v1/map/overview?period=P90D`: typed models, domain/FFI mapping, stable error classification, and a versioned overview cache with a 1-hour freshness window, cached-first display, refresh checks on map/app activation and manual pull-down refresh, timeout-bounded requests, and no partial-cache overwrites.
- Handle overview download failures gracefully: requests use the client's bounded connect/global timeouts; timeout, network, redirect, HTTP, parse, or invalid-response outcomes stop the loading state, keep cached overview or catalog fallback, show an actionable error/retry notice, and never hang or write partial data.
- Render map marker colors and a legend from the API's `trend_status` only (`rising`, `falling`, `stable`, `unknown`, with unknown/absent values normalized to `unknown`) using a color-blind-safe palette plus non-color cues (arrows/symbols and labels). Do not claim shippability; omit the "not shippable" category until an authoritative source exists.
- Add a selected-station preview card showing name, river, latest level/unit (datum qualifier when available and `normalnull`), 24 h delta, `trend_status`, reference `level_status`, 90-day `range_status`, measurement time, and stale/no-data state. Tapping a marker previews it; "Open details" commits the selection (saved last station and recents) and opens `DashboardPage`.
- Add a persistent quick-access strip for saved last and recent stations (deduplicated, existing cap of three) with a primary tap opening the dashboard and a separate locate action centering/highlighting the station on the map when it has map coordinates; hide the strip when empty and disable Locate for stations not on the map.
- Add a "Nearest station" map action that finds the single closest station with finite coordinates to the current map center using the existing haversine logic (works for overview and catalog-fallback markers), centers/highlights it, and shows its distance in the card. GPS/location acquisition stays out of this change (issue #4).
- Reuse the existing `StationPickerPage` for search and recent-station selection via a map search action/menu. Preserve the map viewport and selected preview when navigating to the dashboard and back; keep the Germany overview on launch without auto-zoom.
- Handle loading, offline/cached, freshness, timeout/network/server/parse errors, retry, empty-catalog, missing-coordinate, stale/no-data, and unavailable-overview states. If the overview endpoint is unavailable (for example an older server returning route-not-found), never toggle the global configuration-banner loop: keep cached overview or fall back to cached station-catalog markers with neutral/unknown status and show an actionable notice.
- Update QML packaging/build metadata, release version/changelog, German translations, user-facing copy, README, and offline/live/device verification.

## Capabilities

### New Capabilities

- `map-landing-page`: Root map landing behavior: offline Germany/river vector rendering, station marker and trend-status legend, selected-station preview card, quick-access strip, map-center nearest action, map/dashboard navigation and state preservation, accessibility, and map loading/offline/freshness/timeout/error states.

### Modified Capabilities

- `api-client`: Add fetching and mapping of `/api/v1/map/overview?period=P90D`, request/response validation (including absent/null `datum`, unknown status normalization, gzip handling, bounded timeouts), error-kind propagation, and versioned overview cache with API-base scoping, freshness, and offline/timeout fallback semantics.
- `station-catalog`: Missing/unresolvable selections clear to the map landing prompt instead of demo data.
- `water-level-dashboard`: Update launch and cleared-selection behavior because the map replaces the demo-data landing screen; the dashboard remains the detail page for a selected station and the cover keeps its no-station placeholder while saved-station launch still refreshes cover data.
- `app-configuration`: Successful connection tests swap the client, refresh the current dashboard, and reload the map overview with the new client without stale in-flight responses; fresh-install setup banner behavior applies to the map landing screen.

## Impact

- **Code**: `rust/src/{models,domain,client,cache,error,lib}.rs`, new fixtures/tests and bridge smoke updates; `src/appcontroller.{h,cpp}`; new map QML page/components and bundled geometry data; `qml/harbour-wasserspiegel.qml`, `qml/pages/{DashboardPage,StationPickerPage,AboutPage,LogsPage}.qml`, cover; `wasserspiegel.pro`, `rpm/wasserspiegel.spec` version/changelog as needed; `translations/harbour-wasserspiegel-de.ts`; `README.md`, `docs/review-learnings.md`.
- **API dependency**: Uses the public `https://api.wasserspiegel.info/api/v1/map/overview?period=P90D` endpoint; live `/healthz` is v0.3.0 and serves gzip (~84.5 KB on the wire, ~398 KB decompressed) for 788 stations. The deployed v0.3.0 predates the unified-unit/`datum` change (#27), so the current live overview omits `datum`; the plan must tolerate a missing/null `datum` until that backend change is deployed. No backend changes are required by this app change. All requests stay HTTPS-only, unauthenticated, and timeout-bounded.
- **Data/assets**: Adds bundled simplified Germany outline and river geometry with attribution/license notes; no online map tiles or QtLocation dependency.
- **Users**: Launch opens the map instead of demo data; first-time users see a map + pick-station/search prompt; existing saved station and recents are reused by the quick-access strip and selection flows; favorites/star toggles follow in a later change.
- **Out of scope**: Favorites/star toggles (deferred to a follow-up), GPS/location acquisition and `Location` permission (issue #4), authoritative shippability/navigation status, colored river segments or station-to-river geometry mapping, status filter/layer controls (`Rising`/`Falling`/`High`/`Low`/`No data`), a near-high/low map layer, card sparkline, public web landing page, and backend changes.
