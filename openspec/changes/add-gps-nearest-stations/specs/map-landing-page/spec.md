# Spec Delta

## MODIFIED Requirements

### Requirement: Map-center nearest finds the closest geolocated station

A map-center action SHALL find the single closest station with finite coordinates to the current map center using great-circle distance among shown map stations, SHALL center/highlight it, show its distance in km in the preview card, SHALL show an actionable message when none exists, and SHALL itself not start device location acquisition.

#### Scenario: Nearest station is found
- **WHEN** the user triggers the map-center nearest action with stations having valid coordinates available
- **THEN** the closest station to the map center is centered, highlighted, previewed in the card, and shown with its distance in kilometers

#### Scenario: Nearest works with catalog fallback
- **WHEN** only neutral catalog-fallback stations are displayed on the map
- **THEN** the nearest action still finds the closest geolocated station and previews its basic station information with unavailable data placeholders

#### Scenario: Nearest includes stations without current data
- **WHEN** the closest geolocated station has no current latest value or is non-collectable
- **THEN** it is still returned as the closest station and previewed as a neutral no-data card

#### Scenario: No geolocated stations available
- **WHEN** the map-center action runs and no station has finite coordinates
- **THEN** the app shows an actionable no-geolocated-stations message and leaves manual search/map selection available

#### Scenario: No location permission or GPS request
- **WHEN** the user triggers the map-center nearest action
- **THEN** it uses only the current map center and displayed station data, does not start device location acquisition, and performs no background positioning (device location is only used by the separate explicit GPS action)

## ADDED Requirements

### Requirement: Map provides a bottom-left GPS locate action

The map SHALL show a bottom-left GPS locate button opposite the info/legend button; tapping it SHALL run the explicit one-shot GPS lookup with a visible Cancel state, center/zoom on a valid in-bounds fix with a distinct user marker and accuracy when available, keep nearby results usable with a notice when a fix is outside map bounds, and leave the Germany overview unchanged until tapped.

#### Scenario: GPS button is positioned opposite info button
- **WHEN** the map page displays
- **THEN** the GPS IconButton appears bottom-left opposite the bottom-right info/legend button and no location acquisition starts automatically

#### Scenario: Locating state with cancel
- **WHEN** the user taps the GPS button
- **THEN** a locating/refining state with a visible Cancel action is shown while manual map/search remain usable

#### Scenario: Fix centers map on user with marker and nearby list
- **WHEN** a valid in-bounds fix (fresh or recent hint) is applied
- **THEN** the map centers/zooms on the user's location, draws a distinct user marker (+ accuracy label/circle where available), and shows the top-3 nearby list

#### Scenario: Fix outside map bounds stays useful
- **WHEN** a valid fix lies outside the map's Germany bounds
- **THEN** the map does not center/draw an off-map user marker, shows a notice, and still shows the ranked nearby-stations list and manual options

#### Scenario: GPS errors stay actionable on the map
- **WHEN** positioning permission is denied/revoked, Positioning is disabled/unavailable/ambiguous, the app deadline expires without a hint, or station metadata is empty
- **THEN** the map shows combined actionable in-app guidance with Retry and never blocks manual map/search or crashes

### Requirement: Map nearby-stations list previews and commits stations

The map SHALL show the top-3 nearby station rows with name/river and km distance labelled from your location; tapping a row SHALL center/highlight the station and open the preview card (using a neutral fallback preview/highlight if the station is absent from the current overview), Open details SHALL commit through the existing selection flow, closing the card SHALL restore the list if results remain, and GPS distance labels SHALL stay distinct from map-center distance labels.

#### Scenario: Nearby row previews on map
- **WHEN** the user taps a station row in the map nearby list
- **THEN** the map centers/highlights that station and opens the preview card labelled relative to your location; Open details commits it through the existing selection/recents flow

#### Scenario: Catalog-only nearby station previews neutrally
- **WHEN** a nearby result is absent from the current map overview (for example inactive or bundled-only)
- **THEN** the map still highlights/previews it with a neutral unavailable-data card and can commit it, and an overview refresh while previewing it does not break the card

#### Scenario: Nearby list and preview card cooperate
- **WHEN** the preview card is open while nearby results exist
- **THEN** the card remains usable and closing it returns to the nearby results without losing the last fix in memory

#### Scenario: Map-center distance remains distinct
- **WHEN** the preview came from the map-center nearest action instead of GPS
- **THEN** the distance label stays relative to the map center, not your location
