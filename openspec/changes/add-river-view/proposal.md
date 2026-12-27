# Proposal

## Why

Issue #29 asks for a river view so users can inspect one waterway and all of its stations without the distraction of the full map or repeated trips through the station picker/dashboard. The sibling API merged and deployed `GET /api/v1/waters/{water}/overview?period=P10D` (wasserspiegel-api PR #35; verified live on 2026-12-27 with `Rhein` returning stations ordered from origin to mouth and an unknown water returning HTTP 404 `water not found`). The app currently consumes only the map overview, station catalog, and station summary endpoints and has no river page or navigation entry to one.

## What Changes

- **Rust client, domain, and cache**: consume `GET /api/v1/waters/{water}/overview?period=P10D`, percent-encode the water path segment safely (spaces, non-ASCII, punctuation), parse the canonical echoed water name/generated time/period/unit and the existing compact `MapOverviewStation` shape, and preserve the API's origin-to-mouth station order exactly. Map HTTP 404 `water not found` to the existing `not_found` error kind (not configuration or station-not-found) while keeping missing routes as configuration errors. Cache the complete successful response per normalized API base and case-folded requested water with a versioned base-scoped envelope; treat other-base/other-water/corrupt entries as misses and keep existing cache on failed/invalid refresh.
- **Controller state and lifecycle**: add River view properties/invokable and a dedicated request generation/lifecycle so opening/switching rivers loads cache first then refreshes fresh data, manual pull-down refresh forces a fetch, and stale or base-swapped completions cannot overwrite newer/other-river state. Preserve displayed data on network/server/timeout/parse failures; known waters with `stations: []` remain a valid empty state; a `not_found` water shows a river-not-found state without clearing the selected station. Reset/cancel river state on different-base client swap; preserve it on same-base connection tests.
- **River view page**: add a portrait Sailfish Silica page for one river with a native header/context line (canonical water, station count, origin-to-mouth direction, freshness/offline state), pull-down Refresh plus a visible header refresh button for forced refresh, loading/empty/error states, and one row per active station in API order showing station name, river kilometer where finite, current level/unit/datum, 24 h trend, and trend/level/range status cues using symbols/text as well as color. Tapping a row commits that station through the existing selection flow and opens/returns to the dashboard; the page itself makes no per-station summary requests until a row is opened.
- **Navigation from map and station view**: add a secondary River view action to the map station preview card (using the previewed station's water without committing selection and preserving map viewport/preview on Back), and add a River view action to the station dashboard for the current station's water (preserving the current dashboard and selection on Back).
- **Upkeep**: German translations for all new strings/accessibility labels, README API/usage/offline notes, About changelog/version (`0.10.0`) and RPM version (`0.10`, assuming the cover-refresh `0.9` change lands first; adjust if merged in the opposite order), plus deterministic Rust cache/client/domain tests, bridge smoke checks, and on-device verification.
- **Out of scope**: backend/API changes; a new river search/picker or custom period control; branch/tributary traversal or client-side reordering/recomputation; filtering/coloring the main map by river; background wakeups/polling for river view; landscape orientation (tracked separately; app remains portrait-only).

## Capabilities

### New Capabilities

- `river-view`: River page presentation, origin-to-mouth ordering and compact status rendering, freshness/loading/empty/not-found/offline/error states, row-to-dashboard navigation, lifecycle/reset behavior, Sailfish Silica accessibility/localization, and documentation/packaging upkeep.

### Modified Capabilities

- `api-client`: Fetch, validation, error mapping, URL encoding, and per-base/per-water caching for `GET /api/v1/waters/{water}/overview?period=P10D`.
- `map-landing-page`: Map preview card offers River view for the previewed station's water without committing selection or disturbing the preserved map state.
- `water-level-dashboard`: Station dashboard offers River view for the current station's water without changing the selected station or ordinary Back behavior.

## Impact

- **Code**: `rust/src/{client,models,domain,cache,error,lib}.rs` (water overview fetch/domain/cache/error kind/FFI/tests), `rust/smoke/bridge_smoke.cpp`; `src/appcontroller.{h,cpp}` (River view state/actions/generation/lifecycle and shared overview conversion); `qml/pages/RiverPage.qml` (new page/components), `qml/pages/MapPage.qml`, `qml/pages/DashboardPage.qml`, `qml/harbour-wasserspiegel.qml` if needed; `translations/harbour-wasserspiegel{-de,}.ts`; `README.md`, `qml/pages/AboutPage.qml`, `rpm/wasserspiegel.spec`.
- **API/Network**: One unauthenticated `GET /api/v1/waters/{water}/overview?period=P10D` per River view open/refresh (plus cache reads); existing bounded timeouts, rate limit, and error categories; no per-station requests from the river list until a station is opened; no backend changes.
- **Data/Cache**: new base-scoped per-water overview cache files under the existing v2 cache directory; existing map overview, station summary, catalog, settings, recents/favorites, and cover behavior unchanged; no new permissions.
- **Users**: Can traverse all active stations on a river from upstream origin to downstream mouth with current status, open any station directly, and return to the preserved map/dashboard; offline cached rivers remain viewable with existing offline/freshness semantics.
