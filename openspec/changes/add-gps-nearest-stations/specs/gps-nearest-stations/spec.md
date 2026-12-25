# Spec Delta

## Purpose

Defines explicit, privacy-preserving one-shot GPS lookup for finding the closest stations, including timing/hint rules, ranked nearby results, actionable error states, and the required Sailjail and Qt Positioning configuration.

## ADDED Requirements

### Requirement: GPS lookup is explicit, one-shot, and privacy-preserving

The app SHALL request location only after the user taps the map GPS button or the picker's GPS action, SHALL request one fresh fix with a 15 s timeout with no launch/background/continuous tracking, SHALL stop and release acquisition on fix, timeout, cancel, page exit, or app backgrounding, and SHALL keep raw coordinates only in memory without persisting or logging them.

#### Scenario: Map GPS action starts locating
- **WHEN** the user taps the map bottom-left GPS locate button
- **THEN** a locating state is shown and exactly one fresh fix request starts (subject to the last-known hint rule)

#### Scenario: Picker GPS action starts locating
- **WHEN** the user activates the GPS action in the station picker
- **THEN** the same one-shot lookup flow starts and the picker shows a locating state

#### Scenario: No location request on launch or in background
- **WHEN** the app launches, the map opens, or the app is backgrounded without an explicit GPS tap
- **THEN** no location source is started and no location permission request or background tracking occurs

#### Scenario: Acquisition stops on cancel or page exit
- **WHEN** the user cancels the lookup, leaves the page, or backgrounds the app while locating
- **THEN** the active position source is stopped/released and no late update changes the UI

#### Scenario: Coordinates are not persisted or logged
- **WHEN** a location fix is obtained and results are shown
- **THEN** raw latitude/longitude/accuracy are not written to QSettings, station/overview caches, or debug logs, and manual station/search behavior is unaffected

### Requirement: Recent last-known positions act as a hint while a fresh fix is requested

When a lookup starts, the app SHALL use a valid last-known position no older than 5 minutes to show immediate hint results while still requesting one fresh fix; a fresh valid fix SHALL replace the hint, and if the fresh request times out the app SHALL keep the recent hint results. Older, invalid, or missing last-known positions SHALL be ignored.

#### Scenario: Fresh fix replaces hint
- **WHEN** a recent last-known position hint is shown and a fresh fix arrives before timeout
- **THEN** the user position and nearby results update to the fresh fix and the refining/hint state clears

#### Scenario: Recent last-known hint shown immediately
- **WHEN** the lookup starts and the platform supplies a valid last-known position ≤5 minutes old
- **THEN** the map/picker can show hint results immediately while the fresh fix request is still pending

#### Scenario: Timeout keeps a recent hint
- **WHEN** the fresh fix request times out and a recent last-known hint was already applied
- **THEN** the hint results remain displayed with a non-blocking hint/refining-ended state and Retry is available

#### Scenario: Stale or missing last-known position is ignored
- **WHEN** the last-known position is older than 5 minutes, invalid, or absent
- **THEN** it is ignored and the app waits for the fresh fix or reports a timeout error

### Requirement: Top-3 nearest stations are ranked by distance

On a valid fix, the app SHALL compute up to three distinct closest stations from finite station coordinates in the cached station catalog or bundled station-location fallback, sorted by ascending great-circle distance with km values and deterministic station-id tie-breaking, skipping missing or non-finite coordinates and avoiding duplicate IDs.

#### Scenario: Stations are sorted by distance
- **WHEN** a valid fix is available with at least three geolocated stations
- **THEN** the app returns the three closest stations in ascending km order with distance values

#### Scenario: Missing coordinates and duplicates are skipped
- **WHEN** some stations lack finite coordinates or duplicate IDs exist
- **THEN** those entries are skipped and the top-3 list contains distinct geolocated stations

#### Scenario: Deterministic tie handling
- **WHEN** two candidate stations have the same distance
- **THEN** ordering is deterministic by station id and the result is limited to three stations

#### Scenario: Bundled metadata fallback works offline
- **WHEN** the network/catalog cache is unavailable but bundled station locations exist
- **THEN** nearby ranking still works from the bundled locations

#### Scenario: No station metadata available
- **WHEN** no cached or bundled station coordinates are available
- **THEN** the app reports an actionable station-catalog-unavailable error and keeps manual search/map available

### Requirement: Location failures provide actionable guidance and manual fallback

The app SHALL map positioning failures to actionable in-app messages with Retry — permission denied/revoked, Positioning disabled/unavailable, unknown/unavailable source, timeout/no fix, and empty station metadata — SHALL keep manual search and the existing map-center nearest action usable, and SHALL NOT rely on an unverified Settings deep-link or crash.

#### Scenario: Positioning permission denied or revoked
- **WHEN** the positioning source reports access/permission failure
- **THEN** the UI explains that Positioning must be enabled for Wasserspiegel in Sailfish Settings and offers Retry while manual search remains available

#### Scenario: Positioning disabled or service unavailable
- **WHEN** the positioning source reports a closed/disabled service or no usable source
- **THEN** the UI shows an actionable unavailable/disabled message with Retry and the app does not crash

#### Scenario: Timeout with no fix or hint
- **WHEN** the fresh request times out with no recent hint available
- **THEN** the UI shows a no-location/no-fix message with Retry and leaves manual search/map selection usable

#### Scenario: Catalog unavailable during lookup
- **WHEN** a valid fix arrives but no cached or bundled station metadata is available
- **THEN** the app shows the station-catalog-unavailable message with Retry and does not drop the manual station options

### Requirement: Sailjail permission and Qt Positioning dependencies are configured

The packaged app SHALL declare `Permissions=Internet;Location` in `harbour-wasserspiegel.desktop`, link only the allowed Qt Positioning dependency needed for C++ `QGeoPositionInfoSource` (`QT += positioning`, `pkgconfig(Qt5Positioning)`/runtime library), SHALL NOT add `QtLocation`, QML `QtPositioning` imports, or deprecated `qt5-qtdeclarative-import-positioning`, and SHALL pass Harbour/Qt dependency validation.

#### Scenario: Manifest declares semicolon-separated permissions
- **WHEN** the desktop manifest is inspected after packaging
- **THEN** `Permissions=Internet;Location` is present and Internet access remains enabled

#### Scenario: Only allowed positioning dependency is linked
- **WHEN** the app is built and `sfdk check` / Harbour validation runs
- **THEN** Qt Positioning is available to C++ without disallowed API/dependency errors, and no `QtLocation` or deprecated positioning QML package is required

#### Scenario: Stale documentation is corrected
- **WHEN** packaging notes or todo notes are read
- **THEN** they state that current Harbour allows the `Location` permission and Qt Positioning for this app instead of claiming GPS was removed because Harbour forbids it
