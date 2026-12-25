# Design

## Context

See `proposal.md` — Why. The app opens on the map landing page (PR #6): `MapPage.qml` has the bottom-right info/legend button, a PullDownMenu map-center `Nearest station` action backed by Rust `nearest_map_station`, and a preview card that previews on marker tap and commits through **Open details**. `StationPickerPage.qml` provides local search and recents. Station coordinates exist in the cached catalog (`m_stationList`) and bundled `qml/data/germany-map.json` (`m_bundledMapStationData` via `MapView`/`setBundledMapStations`), so ranking can work offline before catalog fetch completes.

Dormant GPS code remains: `AppController::findNearestStation`/`doFindNearest` and Rust `nearest_station` return one nearest catalog station and auto-select it, with no position acquisition/UI. `harbour-wasserspiegel.desktop` currently has `Permissions=Internet`; `notes/harbour-packaging.md` and `notes/todo.md` still claim QtPositioning/Location are disallowed. The map change baseline has been archived into `openspec/specs/` so this change uses `MODIFIED` deltas for the conflicting map/station-catalog scenarios.

Verified in the installed Sailfish OS 5.1 SDK Qt 5.4.2 headers: `QGeoPositionInfoSource` provides `createDefaultSource(QObject*)`, `requestUpdate(int timeout)`, `lastKnownPosition(bool)`, signals `positionUpdated(const QGeoPositionInfo&)`, `updateTimeout()`, `error(QGeoPositionInfoSource::Error)`, and errors `AccessError`, `ClosedError`, `UnknownSourceError`, `NoError`; `QGeoPositionInfo` provides `isValid()`, `coordinate()`, `timestamp()`, and attributes including `HorizontalAccuracy`. Harbour research verified `Location` is allowed in `X-Sailjail` (`Permissions=Internet;Location`, shown as Positioning in Settings) and `libQt5Positioning.so.5`/`qt5-qtpositioning`/`pkgconfig(Qt5Positioning)` are allowed; no QML `QtPositioning` import, `QtLocation`, or deprecated `qt5-qtdeclarative-import-positioning` is needed. Lipstick/launcher checks declared manifest permissions before launch, and Sailfish's GeoClue backend may return a cached response or report setup failures ambiguously — the app cannot promise no OS/launcher permission check at launch, only no position acquisition until explicit tap, and must verify fresh-fix/provider behavior on the real phone. GeoClue may keep its own last-fix cache file (`qtposition-geoclue`) outside Wasserspiegel's settings/cache; privacy copy is scoped to what Wasserspiegel stores/logs/sends.

## Goals / Non-Goals

**Goals:**
- Explicit, one-shot, privacy-preserving GPS lookup with app-owned 15 s deadline, recent last-known hint, fresh-fix significance, page-scoped results, and no launch/background tracking.
- Top-3 ranked nearby stations with km distances and accurate/neutral previews on the map and picker, including catalog-only/bundled results and out-of-bounds fixes.
- Combined actionable failure guidance with Retry and always-available manual search/map-center fallback.
- Correct Sailjail/Qt Positioning packaging, tests, translations, docs/notes updates, and real-device verification.

**Non-Goals:**
- Background/continuous tracking, geofencing, navigation/routing, reverse geocoding.
- Raw coordinate persistence/history in Wasserspiegel QSettings/cache/logs/network.
- Unverified Settings deep-links (in-app guidance + Retry only).
- Favorites (issue #7), backend/API changes, map tiles, QtLocation/QML QtPositioning.

## Decisions

### Acquisition: C++ `QGeoPositionInfoSource` with app-owned deadline and idempotent teardown

Implement one-shot acquisition in C++ (`QT += positioning`; no QML `QtPositioning` import). On explicit request create a fresh source via `QGeoPositionInfoSource::createDefaultSource(this)`, connect `positionUpdated`/`updateTimeout`/`error`, call `requestUpdate(15000)`, and also run an app-owned `QTimer` for the 15 s deadline because `positionUpdated` does not guarantee a fresh fix and provider timeout delivery may differ (GeoClue may return cached `GetPosition` results or ignore failed replies). Never call `startUpdates()`, never create a source at launch, and release with an idempotent teardown: invalidate a monotonically increasing request/generation ID, disconnect signals, stop/release, and `deleteLater()` the source so synchronous provider callbacks or late deliveries cannot mutate state after completion/cancel/repeated taps.

Add `locationState`/`locationLocating`/`locationRefining`/`locationUsingRecentHint`/`locationHasFix`/`locationError`/`locationErrorKind`/`userLatitude`/`userLongitude`/`userAccuracyM`/`nearbyStations` (plus requester/owner tag) properties with complete NOTIFY groups; `Q_INVOKABLE requestNearestStations()` and `cancelLocationLookup()`. Keep C++ glue thin; expose a pure freshness/hint classification helper (Rust or host-testable) for deterministic checks; device/scripted checks cover repeated taps, cancel, and late callbacks.

### Timing, freshness, hint, and deadline state machine

Constants: 15 s deadline, 5 min last-known max age.

1. `requestNearestStations()` (requester = map|picker): cancel existing request, invalidate generation, clear previous error/flags and prior user marker/nearby results; start/continue catalog loading if useful; create source; read `lastKnownPosition(false)`.
2. Accept last-known only if valid, finite/in-range coordinates, valid timestamp, and `0 <= now - timestamp <= 5 min`; apply as immediate hint results/marker with refining state while still starting one fresh request. Older/future/clock-skew/invalid hints are ignored.
3. Start `requestUpdate(15000)` and the app-owned 15 s QTimer.
4. On `positionUpdated`: ignore callbacks with mismatched generation; validate coordinates; classify by fix timestamp — a fix is **fresh** only if its timestamp is within the request-start window (not merely because the signal fired; allow a small clock/DST-free tolerance, e.g. fix timestamp >= requestStart - 2 s and not future-skewed). Invalid/stale updates are ignored as fresh; a valid ≤5 min stale update may be used only as a hint and the app keeps waiting for fresh/deadline. On fresh fix: teardown source, clear locating/refining/hint, replace user fix/accuracy/top-3 results, emit all affected signals.
5. On provider `updateTimeout()` or app-owned deadline: teardown source; if recent hint was applied keep hint results in a non-blocking hint-ended state (no fatal error, Retry remains), otherwise set `locationErrorKind="timeout"` with Retry.
6. On `error`: map `AccessError` to permission denied/revoked guidance; `ClosedError` to Positioning disabled/unavailable; `UnknownSourceError`/null source/setup failure/failed request to combined unavailable/Positioning guidance because GeoClue causes may be ambiguous; timeout without clear cause uses combined Settings guidance + Retry. Teardown source; if hint results already show, keep them visible as context while showing guidance; never crash or block manual actions.
7. On cancel/page exit/backgrounding: teardown source, set locating/refining false, stop callbacks; keep already-obtained in-memory results only for the owning page as defined below. QML calls cancel on PageStatus changes and `Qt.application.stateChanged`; each locating state has a visible Cancel action (map banner/status action and picker action/menu).
8. Privacy: Wasserspiegel does not write raw coordinates to QSettings, station/overview cache, app logs, or API payloads; only in-memory current lookup. Docs/privacy copy state this scope and note the system GeoClue provider may keep its own last-fix cache outside the app; verify provider cache behavior in the sandbox.

Verify on the real phone that one `requestUpdate` can deliver a fresh fix after a recent hint; if the provider returns only a cached response, keep it labelled as a hint and adjust behavior/copy before promising refinement.

### Page ownership and station pool

- Results are owned by the initiating page (`map` or `picker`). A picker lookup must not recenter/show results on the covered map; leaving/reopening the picker cancels and clears picker-visible results; map Back preserves its viewport/preview; API-client swaps cancel active lookup and clear user/nearby result state (`resetMapStateForClientChange`).
- Build the ranking pool from **usable geolocated records**, not merely whether `m_stationList` is non-empty: combine/choose cached catalog + bundled locations (dedupe by id preferring catalog metadata, filter finite/in-range lat/lon). If a valid fix arrives before catalog or the async bundled load, keep the active request pending and rank/publish when metadata arrives — without reacquiring GPS or publishing after cancel. If no usable metadata exists after resolution, show station-catalog-unavailable guidance with Retry.
- Pass result records with id/name/water/latitude/longitude/distanceKm so the map can create a neutral preview/highlight when the station is absent from the current overview; overview refresh while previewing must not break it.

### Rust top-N ranking and distance/accuracy details

Add pure Rust `nearest_stations(stations, lat, lon, limit)` using `domain::haversine_km`, exposed through FFI (e.g. `FfiNearbyStation` with id/name/water/latitude/longitude/distance_km; keep existing `nearest_station`/`nearest_map_station` exports until C++ callers are migrated/retired in the same buildable slice):
- Validate finite and geographic-range lat/lon (lat [-90,90], lon [-180,180]) for user and station; skip invalid records; dedupe by station ID (deterministic retention policy); sort ascending distance then station ID; truncate to limit (UI 3); clamp Haversine intermediate against float roundoff.
- Unit tests: ordering, top-3 limit, missing/non-finite/out-of-range coordinates, duplicate IDs with differing coordinates, known-distance check, tie-break/id determinism, empty list/input, invalid user coordinates.
- UI displays km distance per result and an accuracy label (±X m) whenever `HorizontalAccuracy` is finite and non-negative; missing/invalid accuracy is omitted (not 0 m). GPS distance label says relative to your location; map-center nearest keeps relative to map center.

### Map integration (`MapPage.qml` + `MapView.qml`)

- Bottom-left GPS `IconButton` (`icon-m-gps`) opposite bottom-right info/legend, same dynamic bottom margins/z-order above card; tapping starts lookup; locating/refining shows busy/status with visible Cancel; map-center PullDownMenu item remains as fallback and is relabelled **Nearest to map center**.
- MapView user state (`userLatitude`, `userLongitude`, `userAccuracyM`, `userLocationVisible`) draws a distinct user marker + optional accuracy indication; `centerOnUserLocation(lat, lon)` centers/zooms regionally (e.g. min zoom 3.0) within Germany bounds. Out-of-bounds valid fix: do not center/draw an off-map marker; show notice and keep ranked list/manual options. Germany overview unchanged until GPS tap.
- Compact top-3 nearby panel/list (name/river + km from your location) shown when results exist and preview card closed; tapping row centers/highlights station and opens preview card; if station not in overview, use a neutral fallback preview/highlight from result metadata (own distinct selected marker/override) and still support Open details; closing card returns to nearby list if results remain. Errors show combined actionable in-app Retry guidance (separate from API/map errors; no global `needsConfig`), hint-ended notice subtle. All manual marker/search/map-center actions remain usable.

### Picker integration (`StationPickerPage.qml`)

- PullDownMenu action **Nearby stations (GPS)** clears any active search query and calls the picker-owned request (never GPS on picker open); option **Cancel lookup** while locating and optional clear-nearby to return to recents. Normal Back/navigation behavior preserved; picker lookup does not move map.
- Locating state with Cancel; after results show `Nearby` top-3 rows with name/river + km distance only when trimmed query is empty; selecting commits via existing selector/open-dashboard flow. Typing ≥2 chars shows local search results; a one-character query follows existing query-too-short rule (recents; nearby when query empty). Errors show combined guidance + Retry; manual search/recents offline remain.
- Sync both translation catalogs after About copy lands; real German strings for all new labels/errors/hints/nearby/accuracy/cancel.

### Packaging, permissions, docs, and testing/task ordering

- `harbour-wasserspiegel.desktop`: `Permissions=Internet;Location`. `wasserspiegel.pro`: add `QT += positioning`. `rpm/wasserspiegel.spec`: `BuildRequires: pkgconfig(Qt5Positioning)` only; verify runtime soname dependency and no `QtLocation`/QML QtPositioning/deprecated positioning package via `sfdk check`.
- Update README (remove stale roadmap/dependency claims; GPS/privacy/permission/Positioning Settings/fallback), AboutPage copy/version 0.5.0 + changelog, RPM Version 0.5 + changelog, both `.ts` catalogs, and correct stale `notes/harbour-packaging.md`/`notes/todo.md`.
- Tests/ordering: Rust ranking/policy helpers + fixtures/tests first; keep existing Rust exports until C++ callers are removed in the same compiling slice; move Qt Positioning SDK build/check after `.pro`/manifest/spec changes; add a final `task build` + `task check` after QML, translations, and version bump before `task deploy`. Device verification covers fresh install/upgrade from app grid, permission grant/deny/revoke and relaunch/Retry behavior, provider caching/fresh-fix reality, repeated taps/cancel/late callbacks, map/picker directions and Back/client-swap isolation, cache-only/bundle-only/all-invalid/all-missing-coordinate data, out-of-bounds fix, catalog-only preview, accuracy missing/present, German UI strings, no raw-coordinate app storage/log/network, and `sfdk check`.

## Risks / Trade-offs

- **GeoClue cached response/ambiguous failures and OS permission launcher behavior** -> app-owned deadline/fresh timestamp classification, hint labelling, combined guidance, fresh install/upgrade/relaunch device tests; verify provider behavior early; don't promise OS never checks permissions on launch.
- **Coordinate/preview mismatch or out-of-bounds fix** -> include coordinates/metadata in nearby records, neutral fallback preview/marker, out-of-bounds notice without off-map marker.
- **Page ownership/results leaking or race conditions** -> requester-scoped state, generation-invalidated idempotent teardown, cancel on page/app inactive, client-swap reset, pending metadata re-rank without reacquiring GPS.
- **Qt 5.4/GeoClue provider quirks and dependency naming** -> verify headers/API, use C++ `QT += positioning` + `pkgconfig(Qt5Positioning)`, validate with `sfdk check`.
- **Privacy scope** -> app never stores/logs/transmits raw coordinates; docs explain system provider cache; no API changes.
- **UI overlap** -> bottom-left GPS button/nearby panel/station card/info button z-order and margins tested on device; picker keyboard/search/recents regression checked.
- **Rollback** -> additive code/manifest permission; no data migration; removing positioning source/permission restores prior behavior.

## Migration Plan

1. Rust top-N + freshness/policy helpers, FFI, tests, bridge smoke.
2. C++ QGeoPositionInfoSource lifecycle/deadline/freshness/errors/ownership + packaging manifest/pro/spec; build & Harbour check after dependencies.
3. MapView/MapPage GPS button/user marker/Cancel/nearby panel/preview fallback/out-of-bounds; picker GPS action/list/query rules; both translation catalogs.
4. README/About/notes/version/changelog; final `task build` + `task check`; device verification matrix; review findings; archive change.
