# Proposal

## Why

Users comparing stations along a river currently have to go back to the map or station picker for every station. Issue #28 asks the station view to move to the previous/next station along the river so high-flow progression can be checked quickly. The sibling API has merged main-flow upstream/downstream station links on station detail and summary responses (wasserspiegel-api PR #31), but the app ignores them. The public API at `https://api.wasserspiegel.info` now serves these fields with the graph populated (verified 2026-12-27: `rhein-mannheim` reports upstream `rhein-speyer` and downstream `rhein-worms` on summary/detail; `/healthz` still reports `0.3.0`, so do not infer deployment from the version string). A server without these fields still shows disabled navigation and must not be treated as a passing live test.

## What Changes

- **Summary model and cache**: Parse and expose the summary `station` main-flow links `upstream_same_water_station_id` and `downstream_same_water_station_id` through domain, FFI, and the scoped summary cache. The wire and cache paths share the same lenient normalization/validation so missing, null, empty, non-string, malformed, self-linking, or legacy UUID values mean "no neighbor" without failing the summary or dropping a usable sibling link; older cached summaries and older servers missing these fields load with disabled navigation. Cross-water primary links and the `connections` branch array are deliberately ignored for this flow-oriented first version.
- **Dashboard navigation buttons**: Add visible icon-only upstream and downstream arrow buttons to the station dashboard, enabled only when the current summary provides a valid same-water neighbor and disabled per unavailable state. Tapping one moves to that neighbor in place using the existing selection flow (no new page stack entry) so Back still returns to the preserved map/picker origin.
- **Selection and offline behavior**: Moving to a neighbor updates saved station, recents (case-insensitive ID deduplication, capped at three), favorites state, quick access, dashboard readings/graph/gauge context, and cover. Neighbor metadata (name/river) is resolved from in-memory catalog/map/bundled/recents/favorites data when available, filled from the matching base-scoped cache when only cache is available (without overwriting known metadata), and reconciled with canonical fetched metadata on a successful refresh. Cached neighbor summaries open offline; a failed/absent summary shows the existing error/unavailable state without stale values from the previous station. A genuine station-not-found clears the selection and returns to the existing map landing page even when the dashboard was opened from Favorites or another page was on top. Navigation buttons are cleared/disabled while a newly selected station has no usable loaded summary or while loading/legacy-pending.
- **Upkeep**: German translations and source template for all new labels/accessibility strings, README API/usage notes, About changelog and RPM version/changelog, plus offline Rust/fixture/smoke tests and device verification.
- **Out of scope**: Backend/API changes; cross-water branch/`connections` chooser, upstream/downstream override selection, or routing beyond same-water main-flow neighbors; map recentering/selection changes; new endpoints or summary fields beyond the two main-flow IDs; changing existing selection/recents/favorites rules; landscape orientation support (tracked separately; the app remains portrait-only for now).

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `api-client`: Summary mapping, validation, cache round-trip, and FFI exposure for main-flow navigation neighbor IDs, including legacy/missing/malformed tolerance and older-cache compatibility.
- `water-level-dashboard`: Station dashboard upstream/downstream navigation controls, in-place neighbor selection, endpoint/unavailable state, stale-state reset, offline cached navigation, and lifecycle/accessibility/localization requirements.

## Impact

- **Code**: `rust/src/{models,domain,cache,lib}.rs` (raw fields, domain links, validation/normalization, cache fields/tests, FFI metrics/tests); `rust/smoke/bridge_smoke.cpp`; `src/appcontroller.{h,cpp}` (properties, reset/populate, navigation handler, metadata lookup/recents reconciliation, NOTIFY); `qml/pages/DashboardPage.qml`; `translations/harbour-wasserspiegel{-de,}.ts`; `README.md`, `qml/pages/AboutPage.qml`, `rpm/wasserspiegel.spec`.
- **API**: Consumes additive fields on `GET /api/v1/stations/{id}/summary` `station` (`upstream_same_water_station_id`, `downstream_same_water_station_id`); no new requests and no backend changes.
- **Data**: Additive optional fields in the existing base-scoped station summary cache (`v2/station_*.json`); legacy entries default to no neighbor. Existing QSettings recents/saved station keys unchanged; neighbor moves use the normal selection persistence.
- **Users**: Can step upstream/downstream along the same waterway from the dashboard, including from cached data offline; endpoints and older servers simply show disabled navigation.
