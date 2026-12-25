# Proposal

## Why

The app currently has no way to use the user's location to find nearby stations: GPS acquisition was removed for an outdated Harbour restriction, while the nearest-station computation remains in the Rust/C++ code. Current Harbour allows the `Location` Sailjail permission and Qt Positioning (`QtPositioning 5.2/5.4` / `libQt5Positioning`), and the map landing page now gives a natural place for a one-tap "locate me" flow. Users want to avoid typing a station name or manually zooming into dense river areas such as the Neckar.

## What Changes

- Add explicit user-triggered GPS position acquisition through C++ `QGeoPositionInfoSource` (no QML `QtPositioning` import, no `QtLocation`), with a single fresh fix request and a 15 s timeout. No GPS request on launch, no continuous/background tracking, and the acquisition is stopped on fix, timeout, cancel, page exit, or app backgrounding.
- Add a recent last-known position hint: if the platform provides a last-known position no older than 5 minutes, compute/show nearby results immediately while still requesting a fresh fix. A fresh fix replaces the hint; if the fresh request times out, keep the recent hint results. Older/invalid last-known positions are ignored.
- Add a pure Rust nearest-stations helper returning up to **3** closest stations sorted by great-circle distance with km values, skipping missing/non-finite station coordinates and tie-breaking by station id. Use cached station catalog or bundled station locations when the catalog is not loaded yet.
- Add actionable error handling with Retry for positioning permission denied/revoked, Positioning disabled/unavailable, missing/unknown source, timeout/no fix, and unavailable station metadata. Use in-app guidance (no unverified Settings deep-link); manual search and map-center nearest remain available in every failure state.
- **Map integration:** add a bottom-left floating GPS locate button opposite the info/legend button; keep the existing map-center `Nearest to map center` action as fallback. On a fix, center/zoom the map on the user's location, show a distinct user-position marker (and accuracy when available), and show the top-3 nearby-stations list with distances. Tapping a nearby row centers/highlights that station and opens the existing preview card; **Open details** commits the selection as usual.
- **Picker integration:** add a `Nearby stations (GPS)` action to `StationPickerPage`'s PullDownMenu. After a fix, show the top-3 nearby stations sorted by distance with km labels in the picker list; selecting one commits the station and opens the dashboard. Manual search remains available and takes precedence when typing a query.
- Update packaging/permissions (`Permissions=Internet;Location`, `QT += positioning`, allowed Qt Positioning build/runtime dependency only), translations/German copy, privacy/usage documentation, version/changelog, and correct stale Harbour notes claiming QtPositioning/Location are disallowed.
- Privacy: raw coordinates are kept only in memory for the current lookup, never persisted to QSettings/cache or logged; display accuracy/distance where available and make clear location is used only on explicit request.

## Capabilities

### New Capabilities

- `gps-nearest-stations`: Explicit user-triggered one-shot GPS acquisition, fresh-fix timeout and recent last-known hint rules, top-3 haversine station ranking over cached/bundled metadata, permission/service/timeout/catalog error guidance, privacy/lifecycle rules, and required Sailjail/Qt Positioning manifest/build configuration.

### Modified Capabilities

- `map-landing-page`: Add the bottom-left GPS locate action, user-position marker and map centering/zooming on a fix, top-3 nearby-stations list interaction, locating/refining/error/retry states, and keep the existing map-center nearest action as fallback.
- `station-catalog`: Add the picker GPS action and nearby top-3 station list with distance labels, selection behavior, and error/manual-search fallback while preserving existing search and recents behavior.

## Impact

- **Code**: `rust/src/{domain,lib}.rs` (nearest top-N helper, FFI, tests); `src/appcontroller.{h,cpp}` (Qt PositionInfoSource lifecycle/state/error handling, nearby list/user fix properties); `qml/pages/{MapPage,StationPickerPage,AboutPage}.qml`, `qml/components/MapView.qml` (user marker, map buttons, nearby list); `wasserspiegel.pro`, `harbour-wasserspiegel.desktop`, `rpm/wasserspiegel.spec`; `translations/harbour-wasserspiegel-de.ts`; `README.md`, `notes/harbour-packaging.md`, `notes/todo.md`.
- **Dependencies**: adds allowed Qt Positioning (`QT += positioning`, `BuildRequires: pkgconfig(Qt5Positioning)` / existing Qt5 Positioning library); no `QtLocation`, no deprecated `qt5-qtdeclarative-import-positioning`/`qml(QtPositioning)` package since acquisition is C++.
- **Permissions**: `harbour-wasserspiegel.desktop` becomes `Permissions=Internet;Location` (semicolon-separated; Position in Sailfish Settings).
- **Users**: explicit GPS button on the map and picker action; nearby top-3 list with km distances; works offline from cached/bundled station locations; manual search/map remain available if location is denied, disabled, unavailable, or times out.
- **Out of scope**: background/continuous location, geofencing, navigation/routing, storing coordinate history or raw coordinates, opening system Settings via deep link, favorites (issue #7), backend/API changes, and map tiles/QtLocation.
