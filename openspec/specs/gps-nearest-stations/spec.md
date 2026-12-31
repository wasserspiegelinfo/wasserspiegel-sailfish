# gps-nearest-stations Specification

## Purpose
Defines explicit, privacy-preserving one-shot GPS lookup for finding the closest stations, including timing/hint rules, ranked nearby results, actionable error states, page ownership, and the required Sailjail and Qt Positioning configuration.

## Requirements

### Requirement: GPS lookup is explicit, one-shot, and privacy-preserving

The app SHALL start location acquisition only after the user taps the map GPS button or picker GPS action (the OS launcher may check declared permissions at launch), SHALL request one fix per user action with app-owned 15 s attempt deadlines and at most one automatic retry with a fresh source after a failed first attempt, SHALL stop/release acquisition on fix, final timeout, cancel, page exit, or backgrounding, and SHALL keep raw coordinates out of app QSettings/cache/logs/network.

#### Scenario: Map GPS action starts locating
- **WHEN** the user taps the map bottom-left GPS locate button
- **THEN** a locating state with a visible Cancel action is shown and one lookup starts

#### Scenario: Picker GPS action starts locating
- **WHEN** the user activates Nearby stations (GPS) in the station picker
- **THEN** the same lookup starts and the picker shows a locating state with Cancel

#### Scenario: First attempt cold-start retry
- **WHEN** the first 15 s attempt deadline expires without a fresh fix
- **THEN** the app releases the old source and starts one fresh source attempt while preserving busy/Cancel state and any recent hint/results

#### Scenario: Automatic retry is bounded
- **WHEN** the second 15 s attempt deadline also expires without a fresh fix
- **THEN** no further automatic attempt starts and the existing hint-ended or timeout guidance is shown

#### Scenario: Metadata exceptions to automatic retry
- **WHEN** a recent hint has no ranked results and station metadata has already settled
- **THEN** no location retry starts and catalog-unavailable guidance is shown; a hint still waiting on in-flight metadata may wait or resolve to catalog-unavailable

#### Scenario: No location acquisition on launch or in background
- **WHEN** the app is launched from the app grid or backgrounded without an explicit GPS tap
- **THEN** the app itself does not start position acquisition or background tracking (launcher permission checks are OS behavior)

#### Scenario: Acquisition stops on cancel or page exit
- **WHEN** the user cancels, leaves the page, or backgrounds the app while locating
- **THEN** the position source is invalidated/released immediately and late updates cannot change UI state

#### Scenario: App does not store, log, or transmit raw coordinates
- **WHEN** a fix is obtained and results are shown
- **THEN** raw latitude/longitude/accuracy are not written by Wasserspiegel to QSettings, station/overview caches, app logs, or API payloads; docs note that the system GeoClue provider may maintain its own last-fix cache outside the app

### Requirement: Recent last-known positions hint while a fresh fix is requested

On lookup start the app SHALL use a valid last-known fix ≤5 min old only as an immediate hint while still requesting a fresh fix; an update is fresh only when its timestamp is not older than the original request start window (not merely because positionUpdated fired), stale/invalid updates SHALL NOT be fresh, a fresh fix SHALL replace the hint, and the 15 s attempt deadline SHALL preserve hints across one automatic retry and show hint-ended/timeout after the final attempt.

#### Scenario: Recent last-known hint shown immediately
- **WHEN** the lookup starts and the platform supplies a valid last-known position ≤5 minutes old
- **THEN** hint results can show immediately while the fresh request is pending

#### Scenario: Fresh fix replaces hint
- **WHEN** a fresh valid fix arrives before the final app attempt deadline
- **THEN** user position and nearby results update to the fresh fix and the hint state clears

#### Scenario: Stale or invalid update is not fresh
- **WHEN** positionUpdated delivers invalid data or a cached/stale timestamp older than the request start window
- **THEN** it is ignored as fresh (or kept only as an eligible recent hint, replacing an older hint only if strictly newer) and the app keeps waiting for a fresh fix or attempt deadline

#### Scenario: Recent hint persists across the automatic retry
- **WHEN** the first deadline expires with a recent hint and no fresh fix
- **THEN** the hint/results remain visible during the single automatic retry and a fresh fix still replaces them

#### Scenario: Deadline keeps a recent hint or reports timeout
- **WHEN** the final app-owned 15 s attempt deadline expires without a fresh fix
- **THEN** recent hint results remain with a non-blocking hint-ended state if present; otherwise a timeout error with Retry is shown

#### Scenario: Stale or missing last-known position is ignored
- **WHEN** the last-known position is older than 5 minutes, future/invalid, or absent
- **THEN** it is ignored and only a fresh fix can populate results

### Requirement: Top-3 nearest stations are ranked by distance

On a valid fix, the app SHALL rank up to three distinct closest stations by ascending great-circle distance with km values and deterministic station-id tie-breaking from usable geolocated records in cached catalog or bundled metadata, SHALL skip missing/non-finite/out-of-range coordinates, SHALL include coordinates/metadata for neutral preview when not in the overview, and SHALL clamp float roundoff in distance math.

#### Scenario: Stations are sorted by distance
- **WHEN** a valid fix has at least three geolocated stations
- **THEN** the app returns the three closest stations in ascending km order with known/accepted distance values

#### Scenario: Missing or invalid coordinates are skipped
- **WHEN** candidate stations include missing, non-finite, or out-of-range coordinates or duplicate IDs
- **THEN** unusable/duplicate entries are skipped and the top-3 list has distinct usable stations

#### Scenario: Deterministic tie and duplicate handling
- **WHEN** two distinct stations tie in distance or duplicate IDs carry differing coordinates
- **THEN** deduplication and ordering are deterministic (station id tie-break) and limited to three results

#### Scenario: Bundled metadata fallback works offline
- **WHEN** network/catalog cache is unavailable but bundled station locations have usable coordinates
- **THEN** nearby ranking works from bundled locations

#### Scenario: Result metadata supports catalog-only preview
- **WHEN** a nearby result station is absent from the current map overview
- **THEN** the result carries enough id/name/water/coordinates metadata for the map to highlight/preview it neutrally and commit it

#### Scenario: No station metadata available
- **WHEN** no cached or bundled usable station coordinates exist
- **THEN** an actionable station-catalog-unavailable error is shown and manual search/map remain available

### Requirement: Location accuracy and distance labels are explicit

The app SHALL display a distance value in km for each nearby result and SHALL show an accuracy label whenever a finite non-negative HorizontalAccuracy attribute is present; missing accuracy SHALL be omitted rather than shown as 0 m, and GPS distance labels SHALL say from your location distinct from map-center distance labels.

#### Scenario: Accuracy present
- **WHEN** a fix includes a finite non-negative HorizontalAccuracy in metres
- **THEN** the UI displays an accuracy label (e.g. ±X m) alongside locating/result context

#### Scenario: Accuracy missing
- **WHEN** a fix has no HorizontalAccuracy attribute or an invalid/non-finite value
- **THEN** no accuracy label is shown and the result remains usable

#### Scenario: GPS distance label differs from map-center
- **WHEN** the preview card is populated from a GPS nearby result
- **THEN** the distance is labelled relative to your location, not “from map center”

### Requirement: Location failures provide combined actionable guidance and manual fallback

The app SHALL map positioning failures and ambiguous provider outcomes to actionable in-app guidance with Retry — permission denied/revoked, Positioning disabled/unavailable/source setup failure, timeout/no fix, and empty metadata — SHALL combine Settings guidance when the exact cause is ambiguous, SHALL keep manual search/map-center nearest usable, and SHALL NOT rely on an unverified Settings deep-link or crash.

#### Scenario: Permission denied or revoked
- **WHEN** positioning reports access denial or permission has been revoked
- **THEN** the UI explains enabling Positioning for Wasserspiegel in Sailfish Settings, offers Retry, and keeps manual search/map available

#### Scenario: Disabled, unavailable, or ambiguous provider failure
- **WHEN** the provider reports Closed/UnknownSource/setup failure or a lookup times out without a clear cause
- **THEN** the UI shows combined actionable Positioning/service guidance with Retry and does not crash

#### Scenario: Timeout with no fix or hint
- **WHEN** the final 15 s attempt deadline expires with no recent hint
- **THEN** the UI shows a no-location/no-fix message with Retry and leaves manual options usable

#### Scenario: Catalog unavailable during lookup
- **WHEN** a valid fix arrives but no usable cached/bundled station metadata exists
- **THEN** the UI shows station-catalog-unavailable guidance with Retry and does not drop manual options

#### Scenario: Fresh install and upgrade permission checks
- **WHEN** a fresh install or upgraded app is launched from the app grid and location is denied/revoked
- **THEN** the app handles the OS permission state without crashing, shows guidance, and documents/verifies whether relaunch is needed before Retry works

### Requirement: GPS lookup state is scoped to the initiating page

Each map or picker lookup SHALL publish results/centering only to the initiating page: a picker lookup SHALL NOT recenter the covered map, leaving the picker SHALL cancel/clear picker-visible results, map Back SHALL preserve its viewport/preview, API-client swaps SHALL cancel/clear location state, and a fix arriving before station metadata SHALL wait and rank when usable metadata arrives without reacquiring GPS or publishing after cancel.

#### Scenario: Picker lookup does not move map
- **WHEN** the user looks up nearby stations from the picker and returns to the map
- **THEN** the map keeps its prior viewport/preview and does not show picker results as map results

#### Scenario: Leaving picker clears picker results
- **WHEN** the picker is closed or reopened after a picker lookup
- **THEN** stale picker-visible nearby results are cleared and no late callback from the cancelled request updates it

#### Scenario: Fix arrives before station metadata
- **WHEN** a valid fix completes before catalog/bundled metadata is loaded
- **THEN** the GPS source/deadline stop immediately, the request enters a waiting-for-metadata state, retries ranking when catalog and bundled loads complete or fail, publishes when usable metadata arrives without restarting GPS, and emits catalog-unavailable only once no metadata source is still in flight and no usable stations exist; cancelled requests never publish

#### Scenario: API client swap clears location state
- **WHEN** the API base/client is swapped successfully
- **THEN** any active lookup is cancelled and nearby/user-location result state is cleared until a new explicit lookup

#### Scenario: New request supersedes an active lookup
- **WHEN** a map or picker lookup starts while another lookup is active
- **THEN** the older request stops and cannot publish later callbacks, already-published map results remain intact, and the new requester owns the new results

#### Scenario: Cancel keeps published hint/results
- **WHEN** the owning user cancels while locating/refining after a recent hint was already published
- **THEN** acquisition stops and the already-published hint/results/marker remain in memory for that owner (picker results still clear on leave)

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
