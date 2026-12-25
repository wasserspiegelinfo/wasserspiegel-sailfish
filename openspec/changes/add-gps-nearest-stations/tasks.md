# Tasks

## 1. Rust nearby-station ranking and FFI

- [ ] 1.1 Add pure Rust top-N nearest-station logic in `rust/src/domain.rs` using existing `haversine_km`: accept finite user coordinates, skip stations with missing/non-finite coordinates, deduplicate by station ID, sort by distance ascending with deterministic station-ID tie-breaking, truncate to `limit`, and return id/name/water/distance_km; add unit tests for ordering, top-3 limit, missing/non-finite coordinates, duplicates, tie-breaking, empty list, and non-finite user coordinates. Verify with `cargo test --manifest-path rust/Cargo.toml --lib`.
- [ ] 1.2 Expose the nearest top-N helper through the cxx bridge (`FfiNearbyStation`/`nearest_stations(list, lat, lon, limit)`), update `rust/smoke/bridge_smoke.cpp` to print top-3 results, and ensure the existing map-center `nearest_map_station` remains distinct/working; retire or adapt the dormant single-auto-select `findNearestStation` path if unused. Verify with `task test`, `task lint`, and `task smoke` (with `WASSERSPIEGEL_API` set).

## 2. C++ GPS acquisition, state, errors, and positioning packaging

- [ ] 2.1 Add one-shot location acquisition to `src/appcontroller.{h,cpp}` using `QGeoPositionInfoSource::createDefaultSource` with `requestUpdate(15000)`: explicit `requestNearestStations()`/`cancelLocationLookup()`, no launch/background/continuous tracking, release source on fix/timeout/error/cancel/page exit, ≤5 min last-known hint shown immediately while refining and kept on timeout, fresh fix replaces hint, stale/invalid hints ignored, and raw coordinates never persisted/logged. Expose locating/refining/hint/error state, user fix + accuracy, and top-3 `nearbyStations` with complete NOTIFY signal groups; rank over `m_stationList` or converted `m_bundledMapStationData` fallback; map Qt errors (`AccessError`→permission, `ClosedError`→disabled, `UnknownSourceError`/null→unavailable) and timeout/catalog errors to stable kinds/messages with Retry/manual fallback. Verify with `task build` (clean committed tree), code review of lifecycle/NOTIFY/no-persistence, and no raw coordinate logging.
- [ ] 2.2 Configure allowed Qt Positioning packaging: add `QT += positioning` in `wasserspiegel.pro` (no QML QtPositioning import), set `Permissions=Internet;Location` in `harbour-wasserspiegel.desktop`, add only the needed `BuildRequires: pkgconfig(Qt5Positioning)` in `rpm/wasserspiegel.spec` (no `QtLocation`, no deprecated `qt5-qtdeclarative-import-positioning`/`qml(QtPositioning)` package). Verify by inspecting the manifest/pro/spec and building/checking in 2.3.
- [ ] 2.3 Build and validate the Sailfish package on a clean committed tree: run `task build` (or `sfdk build --prepare`) and `task check`/`sfdk check`, confirming the Qt Positioning dependency resolves, `Permissions=Internet;Location` is accepted, no disallowed API/dependency errors occur, and the existing `Internet` permission remains. Record results.

## 3. Map GPS button, user marker, and nearby list

- [ ] 3.1 Add user-position rendering to `qml/components/MapView.qml`: user fix/accuracy/visible properties, distinct user marker (+ optional accuracy indication) drawn above map layers/culling appropriately, and `centerOnUserLocation(lat, lon)` that centers/zooms to a regional level within bounds; keep Germany overview untouched until GPS is tapped. Verify with `task build` and grep no QtLocation/QML QtPositioning imports.
- [ ] 3.2 Update `qml/pages/MapPage.qml`: add bottom-left GPS locate `IconButton` (`icon-m-gps`) opposite the bottom-right info/legend button with matching dynamic bottom margins, trigger `requestNearestStations()`, show locating/refining/using-recent-hint states and actionable error/retry UI, center/zoom on new fixes, show the top-3 nearby-stations panel with name/river/km distance, tap rows to center/highlight and open the preview card, preserve/restore nearby list around card open/close, keep manual map/search/map-center nearest available, and rename the existing map-center menu item to clarify it is map-center nearest. Verify with `task build` and inspect map/gesture/card interactions.

## 4. Station picker GPS action and localization

- [ ] 4.1 Update `qml/pages/StationPickerPage.qml` with a PullDownMenu `Nearby stations (GPS)` action (no launch-on-open GPS), locating/refining UI, top-3 `Nearby` list sorted by km when query length is <2, row commit/open-dashboard behavior, local search precedence at ≥2 chars, actionable error/retry and optional clear-nearby action, preserving recents/search focus behavior. Verify with `task build`.
- [ ] 4.2 Add all new GPS/map/picker/nearby/error/retry/privacy/nearest-map-center strings to `translations/harbour-wasserspiegel-de.ts` with real German translations, remove obsolete entries, and verify every new `qsTr` key has non-empty German text (grep unfinished/empty; `lupdate` does not fail on missing translations); commit updated `.ts` before `--prepare`.

## 5. Documentation, stale notes, and release metadata

- [ ] 5.1 Correct `notes/harbour-packaging.md` and `notes/todo.md` to state current Harbour allows `Location` (semantic `Permissions=Internet;Location`, shown as Positioning) and Qt Positioning for C++ `QGeoPositionInfoSource`; update `README.md` with GPS usage/privacy/no-persistence/fallback and Positioning Settings guidance; update `AboutPage.qml` copy/version to `0.5.0` and `rpm/wasserspiegel.spec` `Version` to `0.5` with a `%changelog` entry covering GPS nearby lookup and map/picker integration. Verify documented paths/commands exist, version strings match, and no stale “Harbour disallows QtPositioning/Location” claim remains.

## 6. Integration and device verification

- [ ] 6.1 Run offline and host integration checks (`task test`, `task lint`, `task smoke` with `WASSERSPIEGEL_API`/`task test:live` to confirm no regression) and record results; fix failures.
- [ ] 6.2 Deploy to the Sailfish OS phone (`task deploy`) and verify: no GPS request on launch/background/picker open; map bottom-left GPS button and picker action; fresh fix centers map with user marker/accuracy and top-3 nearby list; recent last-known hint/refining and timeout fallback; location disabled, permission denied/revoked, unavailable source, timeout, and empty-catalog guidance with Retry; manual search/map-center nearest still work; cancel/page exit/background stops acquisition; no raw coordinates in QSettings/cache/debug log; map nearby row preview/Open details/commit; picker nearby selection/dashboard; top-3 sorting/km distances; German UI strings; record results.
- [ ] 6.3 Review implementation/device findings against `docs/review-learnings.md`, apply or consciously rule out each relevant checklist item, add any new reusable lesson, and confirm all tracked tasks are complete.

## Workflow follow-up

- Run plan review and PR review (open-code-review/Kimi as requested by the user) before merging; archive the change after implementation, device verification, and review fixes.
- Re-check on-device Positioning permission/Geoclue behavior and exact Qt Positioning RPM dependency wording if Sailfish/Harbour SDK rules change.
