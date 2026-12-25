# Proposal

## Why

The app currently has no way to use the user's location to find nearby stations: GPS acquisition was removed for an outdated Harbour restriction, while the nearest-station computation remains in the Rust/C++ code. Current Harbour allows the `Location` Sailjail permission and Qt Positioning (`QtPositioning 5.2/5.4` / `libQt5Positioning`), and the map landing page now gives a natural place for a one-tap "locate me" flow. Users want to avoid typing a station name or manually zooming into dense river areas such as the Neckar.

## What Changes

- Add explicit user-triggered GPS position acquisition through C++ `QGeoPositionInfoSource` (no QML `QtPositioning` import, no `QtLocation`), with a single fix request and an app-owned 15 s deadline. The app does no location acquisition on launch (the OS launcher may check declared permissions) and no continuous/background tracking; acquisition stops on fix, timeout, cancel, page exit, or app backgrounding.
- Add a recent last-known position hint: if the platform provides a valid last-known position no older than 5 minutes, compute/show nearby results immediately while still requesting a fresh fix. A fresh fix must have a fresh fix timestamp (not merely a `positionUpdated` signal) and replaces the hint; if the deadline/provider times out, keep the recent hint results. Older/invalid/stale updates are not treated as fresh.
- Add a pure Rust nearest-stations helper returning up to **3** closest stations sorted by great-circle distance with km values, validating finite/geographic-range coordinates, deduplicating/tie-breaking deterministically by station id, and carrying coordinates/metadata for neutral preview when a station is absent from the map overview. Use usable geolocated cached-catalog or bundled records; wait/re-rank if a fix arrives before metadata.
- Add actionable combined error guidance with Retry for positioning permission denied/revoked, Positioning disabled/unavailable/ambiguous provider failure, timeout/no fix, and unavailable station metadata. Use in-app guidance (no unverified Settings deep-link); manual search and map-center nearest remain available in every failure state.
- **Map integration:** add a bottom-left floating GPS locate button opposite the info/legend button with a visible Cancel state; keep the existing map-center nearest action as fallback. On an in-bounds fix, center/zoom on the user's location, show a distinct user-position marker (and accuracy label when available), and show the top-3 nearby list with distances labelled from your location. Out-of-bounds fixes keep the ranked list with a notice without an off-map marker. Tapping a nearby row centers/highlights it (neutral fallback preview if absent from overview) and opens the preview card; **Open details** commits as usual.
- **Picker integration:** add a `Nearby stations (GPS)` action to `StationPickerPage`'s PullDownMenu; it clears any active query and shows the picker-owned top-3 nearby list with km labels when the query is empty. Selecting one commits the station and opens the dashboard; manual search overrides nearby results at ≥2 characters; leaving/reopening the picker cancels/clears picker results without moving the covered map.
- Update packaging/permissions (`Permissions=Internet;Location`, `QT += positioning`, allowed Qt Positioning build/runtime dependency only), both translation catalogs/German copy, privacy/usage documentation, version/changelog/About copy, and correct stale Harbour notes claiming QtPositioning/Location are disallowed.
- Privacy: Wasserspiegel keeps raw coordinates only in memory for the current lookup and never writes them to its QSettings, station/overview caches, app logs, or API payloads; docs note that the system GeoClue provider may maintain its own last-fix cache outside the app. Display accuracy/distance where available and make clear location is used only on explicit request.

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
