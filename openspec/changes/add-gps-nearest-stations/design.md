# Design

## Context

See `proposal.md` — Why. The app currently opens on the map landing page (PR #6): `MapPage.qml` has the bottom-right info/legend button, a PullDownMenu map-center `Nearest station` action backed by the Rust `nearest_map_station` helper, and a station preview card that previews on marker tap and commits through **Open details**. `StationPickerPage.qml` provides local search and recents. Station coordinates exist in the API station catalog cache (`m_stationList`) and in the bundled `qml/data/germany-map.json` snapshot (loaded into `m_bundledMapStationData` via `MapView`/`setBundledMapStations`), so nearest ranking can work offline before the catalog fetch completes.

Dormant GPS code remains from the pre-Sailfish-map implementation: `AppController::findNearestStation`/`doFindNearest` and Rust `nearest_station` return one nearest catalog station and auto-select it, but there is no position acquisition or UI trigger. Current `harbour-wasserspiegel.desktop` has `Permissions=Internet`; `notes/harbour-packaging.md` and `notes/todo.md` still incorrectly claim QtPositioning/Location are disallowed.

Verified in the installed Sailfish OS 5.1 SDK Qt 5.4.2 headers:

- `QGeoPositionInfoSource` provides `createDefaultSource(QObject*)`, `requestUpdate(int timeout)`, `lastKnownPosition(bool fromSatellitePositioningMethodsOnly = false)`, signals `positionUpdated(const QGeoPositionInfo&)`, `updateTimeout()`, `error(QGeoPositionInfoSource::Error)`, and errors `AccessError`, `ClosedError`, `UnknownSourceError`, `NoError`. `startUpdates`/`stopUpdates` exist but are not needed for one-shot fixes.
- `QGeoPositionInfo` provides `isValid()`, `coordinate()`, `timestamp()`, and attributes including `HorizontalAccuracy` via `hasAttribute`/`attribute`.
- The issue research verified current Harbour allows `Location` in `X-Sailjail` (`Permissions=Internet;Location`, shown as Positioning in Settings), QtPositioning 5.2/5.4 QML imports, and `libQt5Positioning.so.5`/`qt5-qtpositioning`; the old `qt5-qtdeclarative-import-positioning` is deprecated and QtLocation is unnecessary here. Confirm exact RPM dependency syntax with `sfdk check` during implementation.

## Goals / Non-Goals

**Goals:**
- Add explicit, one-shot, privacy-preserving GPS lookup with a fresh-fix timeout and recent last-known hint.
- Show ranked top-3 nearby stations with distances on the map (user marker/centering + list + preview interaction) and in the station picker.
- Keep manual search, map selection, bundled/cached fallback, and the existing map-center nearest action available in every failure state.
- Update packaging/permissions/docs/translations and correct stale Harbour notes, with testable pure Rust ranking logic and real-device Sailfish verification.

**Non-Goals:**
- Background/continuous tracking, geofencing, navigation/routing, reverse geocoding.
- Storing raw coordinates or location history in QSettings/cache/logs.
- Opening Sailfish Settings via an unverified deep-link (show in-app guidance + Retry instead).
- Favorites (issue #7), backend/API changes, map tiles, or `QtLocation`/QML `QtPositioning` imports.

## Decisions

### Acquisition: C++ `QGeoPositionInfoSource` in `AppController`

Implement position acquisition in C++ with `QGeoPositionInfoSource::createDefaultSource(this)` (add `QT += positioning`; no QML `QtPositioning` import). On an explicit request, create a fresh source object, connect `positionUpdated`, `updateTimeout`, and `error`, call `requestUpdate(15000)` once, and release/delete the source on fix, timeout, error, cancel, page exit, or app backgrounding. Never call `startUpdates()`, never create a source at launch, and never leave a source alive after a completed/cancelled lookup so late updates cannot mutate state. This keeps lifecycle/privacy beside the other controller logic and avoids QML import/version pitfalls; QML only calls controller methods/properties.

Add state to `AppController` with complete NOTIFY grouping (emit every affected property together per `docs/review-learnings.md`):
- `locationLocating` (request in progress), `locationRefining`/hint state or a compact `locationState` (`idle|locating|refining|ready|error`), `locationUsingRecentHint`, `locationHasFix`, `locationError`, `locationErrorKind`, `userLatitude`, `userLongitude`, `userAccuracyM`, `nearbyStations` (`QVariantList` of `{id,name,water,distanceKm}`), and signals `locationStateChanged`, `locationResultChanged`, `nearbyStationsChanged` (or one cohesive group emitted together).
- `Q_INVOKABLE void requestNearestStations()`, `cancelLocationLookup()`; `requestNearestStations()` retries from a clean state. A QML-visible helper property/method may expose current fix presence; raw coordinates only live in memory.

### Timing, recent last-known hint, and fresh-fix lifecycle

Constants: fresh fix timeout **15 s**, last-known max age **5 min** (`300000 ms`). On `requestNearestStations()`:
1. Cancel/release any active source and clear the previous error; reset prior user marker/nearby list for the new lookup (unless immediately replaced by hint) so stale results do not masquerade as current location.
2. Start catalog loading if useful (`ensureStationListLoaded()`); ranking uses `m_stationList` if non-empty, otherwise converts `m_bundledMapStationData` to summary records; if neither exists when a fix arrives, report catalog-unavailable error while keeping manual options.
3. Read `lastKnownPosition(false)`. Accept it only if `isValid()`, finite coordinate, valid timestamp, `0 <= now - timestamp <= 5 min` (reject older/future/clock-skew invalid). If accepted, immediately set user marker/fix + compute/emit top-3 nearby results as a hint and show a refining/locating state, while still starting one fresh fix request.
4. Call `requestUpdate(15000)`.
5. On `positionUpdated`: validate finite coordinate and valid position; if invalid, ignore and let timeout handle; on valid, release source, clear locating/refining/hint, replace user fix/accuracy/top-3 list with fresh results, emit all affected signals, re-center map.
6. On `updateTimeout`: release source. If a recent hint was already applied, keep the hint results and stop in a non-blocking "using recent hint"/ready state (Retry remains available), no fatal error. Otherwise set a timeout error (`locationErrorKind="timeout"`) with Retry and keep manual UI usable.
7. On `error`: map `AccessError` -> `permission`, `ClosedError` -> `disabled`, `UnknownSourceError`/null source -> `unavailable`; release source, set actionable in-app message + Retry; if hint results were already shown, keep them visible as context while showing guidance (or keep manual fallback); never crash or block.
8. On cancel/page exit/app background: release source immediately, set locating/refining false, keep already-obtained in-memory results (or leave them for map) but stop further updates. QML hooks `PageStatus`/`Qt.application.stateChanged` for both map and picker call `cancelLocationLookup()`. No raw coordinates are written to settings, cache, or logs.

### Station ranking: pure Rust top-N helper

Add a pure Rust function (domain) and FFI export to return up to `limit` nearest stations from summary records, using existing `domain::haversine_km`:
- Skip non-finite user lat/lon (return empty) and skip stations with missing/non-finite coordinates.
- Deduplicate by station ID; sort by `distance_km` ascending, tie-break by station ID lexicographically; truncate to `limit` (UI requests 3).
- Return `{id, name, water, distance_km}` records; reuse/rename `FfiNearestMapStation` or add `FfiNearestStation` for clarity. Keep existing `nearest_map_station` map-center behavior distinct; retire or adapt the dormant single-auto-select `findNearestStation`/`doFindNearest` path to avoid duplicate behavior (no GPS action uses auto-select).
- Unit tests: ordering, top-3 limit, missing/non-finite coords, duplicate IDs, deterministic tie/id ordering, empty list, non-finite user coordinates, distance accuracy; update `rust/smoke/bridge_smoke.cpp` to print top-3 results.

### Map integration (`MapPage.qml` + `MapView.qml`)

- Add a bottom-left floating GPS `IconButton` (`icon-m-gps`) mirroring the bottom-right info/legend button (safe margins, moves above the station card when visible, `z` above map). It triggers `appController.requestNearestStations()`; while locating/refining show a visible locating state (BusyIndicator/label or status banner) without blocking the map. Map-center nearest in PullDownMenu remains as fallback; rename its label to **Nearest to map center** to distinguish it from GPS.
- Add MapView user-location state: `userLatitude`, `userLongitude`, `userAccuracyM`, `userLocationVisible`; draw a distinct user-position marker (e.g. blue/white dot with ring) and optional accuracy circle/indicator when finite and reasonable. Add `centerOnUserLocation(lat, lon)` that centers and sets a regional minimum zoom (e.g. 3.0) within existing bounds; MapPage listens to a location-result/fix signal and calls it when a new fix (hint or fresh) arrives, while keeping the Germany overview until the user taps GPS.
- Show a compact `"Nearby stations"` panel/list (up to 3 rows, name/river + km distance) when nearby results exist and no preview card is open. Tapping a row centers/highlights the station and opens the existing preview card (distance already shown); **Open details** commits through the existing selection flow. Closing the preview card returns to the nearby list if results remain in memory. The list reuses the map's station lookup/center logic and stays above other overlays.
- Show actionable location error/retry banner (separate from API/map errors; do not toggle global `needsConfig`), and a subtle "Using recent location" note when the hint fallback is used. Manual marker/search/map-center actions stay usable in all states.
- Update translations (map labels, GPS/retry/error/accuracy/nearby strings) and About/README privacy copy ("location only when you tap GPS; not stored").

### Picker integration (`StationPickerPage.qml`)

- Add a PullDownMenu action **Nearby stations (GPS)** calling the same controller request (and a retry action when an error is shown; optional clear-nearby action to return to recents). Never start GPS on picker open.
- While locating/refining, show a locating indicator; after results, show a `Nearby` section/list (top 3 rows with name/river and km distance) when the search query has fewer than 2 characters and nearby results exist. Tapping a row commits via existing `selectStation` and opens the dashboard using the existing picker flow. Typing a ≥2-character query shows local search results as before; if no nearby results/error, recents/search continue normally.
- Show actionable permission/service/timeout/catalog errors with a Retry action; manual search/recents remain usable offline. Keep existing search focus/z-order behavior untouched.

### Packaging, permissions, docs, and versioning

- `harbour-wasserspiegel.desktop`: `Permissions=Internet;Location` (semicolon-separated; Internet retained).
- `wasserspiegel.pro`: add `QT += positioning` alongside `concurrent`; no QML `QtPositioning` import.
- `rpm/wasserspiegel.spec`: add only allowed build dependency (`BuildRequires: pkgconfig(Qt5Positioning)`); verify runtime linkage (`libQt5Positioning.so.5()(64bit)`) and that no `qt5-qtdeclarative-import-positioning`/`qml(QtPositioning)`/`QtLocation` dependency is needed; validate with `sfdk check`.
- Update `notes/harbour-packaging.md` and `notes/todo.md` to remove stale "Harbour disallows QtPositioning/Location" claims and document the current allowed permission/libraries and the one-shot C++ approach.
- Update README (GPS action, top-3 nearby list, privacy/no persistence, permissions/Positioning setting, map-center fallback, offline/bundled fallback) and AboutPage copy/version; bump `AboutPage` version string and RPM `Version` to `0.5` plus `%changelog` entry; add all new strings with real German translations and verify no unfinished/empty entries.
- Do not add location data to settings/cache; no new backend or API dependency.

### Testing and task sequencing

- Offline Rust tests/helpers first (top-N ranking, FFI, bridge smoke) and `task test`/`task lint`.
- C++/QML implementation next (source lifecycle/state/error mapping, MapPage/MapView buttons/marker/list, picker list/action, translations/packaging/notes/docs/version), keeping C++ glue thin and branchy logic in Rust where practical.
- Build/validate with `task build` (`sfdk build --prepare`; clean committed tree) and `sfdk check` (Harbour + rpmlint; confirm permissions/libraries/dependencies); live tests not affected but run `task smoke`.
- Device verification on Sailfish OS phone: launch with no GPS request; map GPS button + picker action; fresh fix; recent last-known hint/refine; timeout/retry (e.g. disable location/move indoors); permission denied/revoked and Positioning disabled/unavailable guidance; cached/bundled catalog offline; top-3 ordering/distance; map center/zoom/user marker/accuracy; nearby row preview/Open details/commit; picker nearby select/dashboard; map-center nearest fallback; cancel/page exit/background stops acquisition; no coordinate persistence/logs; German strings; `sfdk check` passes.
- Risks/trade-offs: GPS accuracy indoors/mLSDB; clock skew/timestamp validity; permission prompts/Geoclue behavior under Sailjail need real-device verification; Qt 5.4 signal/API specifics; bottom-left button/list may collide with station card/layout (test card open/close); location provider may be unavailable on emulator/SDK; no C++ host test harness for QGeoPositionInfoSource (keep mapping/ranking pure Rust and verify UI on device); future backend/API contract unaffected.

## Risks / Trade-offs

- **GPS inaccuracies/indoor availability and permission UX under Sailjail** -> show accuracy/hint/refining states, 15 s timeout, Retry and manual fallback; verify real device Settings/permission flows and location on/off.
- **Last-known hint can be slightly stale/clock-skewed** -> enforce ≤5 min age and valid timestamp; reject future/invalid; fresh fix replaces hint; timeout keeps hint only when recent.
- **Qt Positioning dependency/package naming on Sailfish 5.1/5.2** -> use C++ `QT += positioning` + `pkgconfig(Qt5Positioning)`, verify with `sfdk check`; avoid deprecated QML package/QtLocation.
- **Bottom-left GPS button/nearby list overlap with station card/info button** -> mirror bottom margins dynamically above the card, z-order overlays, verify on device with card open/closed.
- **Privacy** -> no raw coordinate persistence/logging; only in-memory current lookup; no background/startUpdates; cancel on page/app inactive.
- **Rollback**: additive code/properties/manifest permission; removing `QGeoPositionInfoSource`/manifest permission restores prior behavior; no cached/settings location data to migrate.

## Migration Plan

1. Rust ranking/FFI + tests/bridge smoke; verify `cargo test`/`task lint`.
2. C++ `QGeoPositionInfoSource` lifecycle/state/errors + Rust top-3 integration; add manifest/pro/spec dependencies.
3. MapView/MapPage GPS button/marker/nearby list and picker GPS action/list; translations, About/README, notes corrections, version/changelog.
4. Build/check (`task build`, `sfdk check`) and device verification matrix; record results, fix findings, then review/merge; no data migration needed.
