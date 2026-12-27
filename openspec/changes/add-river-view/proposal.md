# Proposal

## Why

Issue #29 asks for a river view so users can inspect one waterway and all of its stations without the distraction of the full map or repeated trips through the station picker/dashboard. The sibling API merged and deployed `GET /api/v1/waters/{water}/overview?period=P10D` (wasserspiegel-api PR #35; verified live on 2026-12-27 with `Rhein` returning stations ordered from origin to mouth and an unknown water returning HTTP 404 `water not found`). The app currently consumes only the map overview, station catalog, and station summary endpoints and has no river page or navigation entry to one.

## What Changes

- **Rust client, domain, and cache**: consume `GET /api/v1/waters/{water}/overview?period=P10D`, percent-encode the water path segment safely (spaces, non-ASCII, punctuation), validate canonical echoed water/generated time/period P10D/unit cm/active stations matching the canonical water and reuse compact `MapOverviewStation` semantics while preserving exact origin-to-mouth order. Classify HTTP 404 by exact/entity-prefix envelopes (`water not found` -> `not_found`, `route not found` -> configuration, `station not found` remains station-specific), not substring matches. Cache the complete successful response per normalized API base and exact trimmed requested water (case-sensitive so `Rhein`/`RHEIN` never merge) with a versioned envelope retaining canonical water separately; treat other-base/other-request/corrupt entries as misses and keep existing cache on failed/invalid refresh.
- **Controller state and lifecycle**: add River view properties/invokables and a dedicated request generation/lifecycle so opening/switching/restoring rivers loads cache first and refreshes only when missing/stale (>1h), fresh cached opens make zero requests, explicit header refresh button or pull-down forces a fetch, and stale or base-swapped completions cannot overwrite newer/other-river state. Completion validation uses generation, requested water, and normalized base (not client-holder identity, so same-base connection probes preserve in-flight requests); each RiverPage restores its own requested water on reactivation. Keep River errors page-local without clearing selection or changing global `needsConfig`; preserve displayed data on network/server/timeout/parse failures; known waters with `stations: []` remain valid empty; a `not_found` water shows river-not-found without clearing selection. Reset/cancel river state on different-base swap; preserve it on same-base tests.
- **River view page**: add a portrait Sailfish Silica page for one river with a native header/context line (canonical water, station count, origin-to-mouth direction, freshness/offline state), pull-down Refresh plus a visible header refresh button for forced refresh, loading/empty/error states, and one row per active station in API order showing station name, river kilometer where finite, current level/unit/datum, API 24 h trend (`trend.p1d`, latest minus prior UTC day mean), and trend/level/range status cues using symbols/text as well as color. Tapping a row commits that station through the existing selection flow and opens/returns to the dashboard; the page itself makes no per-station summary requests until a row is opened.
- **Navigation from map and station view**: add a secondary River view action to the map station preview card (using the previewed station's water without committing selection and preserving map viewport/preview on Back), and add a centered River view action to the station dashboard navigation row for the current station's water (preserving the current dashboard and selection on Back).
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
- **API/Network**: Zero requests for a fresh (<1h) cached River view open; one unauthenticated `GET /api/v1/waters/{water}/overview?period=P10D` when missing/stale or when forced by the visible refresh button/pull-down Refresh; existing bounded timeouts, rate limit, and error categories; no per-station requests from the river list until a station is opened; no backend changes.
- **Data/Cache**: new base- and exact-request-scoped per-water overview cache files under the existing v2 cache directory; existing map overview, station summary, catalog, settings, recents/favorites, and cover behavior unchanged; no new permissions.
- **Users**: Can traverse all active stations on a river from upstream origin to downstream mouth with current status, open any station directly, and return to the preserved map/dashboard; offline cached rivers remain viewable with existing offline/freshness semantics.
