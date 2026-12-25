# Spec Delta

## ADDED Requirements

### Requirement: Map provides a GPS locate action with nearby stations

The map SHALL provide a bottom-left GPS locate button opposite the info/legend button; tapping it SHALL run the explicit one-shot location lookup, center/zoom on the user's location with a distinct user-position marker (and accuracy when available), and show the top-3 nearby stations with km distances. Tapping a nearby row SHALL center/highlight that station and open the preview card, while the existing map-center nearest action remains as fallback.

#### Scenario: GPS locate button is positioned opposite info button
- **WHEN** the map page is displayed
- **THEN** a GPS locate IconButton is visible at the bottom-left corner opposite the bottom-right info/legend button, without automatically requesting location

#### Scenario: Locating state is visible
- **WHEN** the user taps the GPS locate button
- **THEN** the map shows a locating/refining state while the one-shot request is in progress and keeps manual map selection/search usable

#### Scenario: Fix centers map on user with marker and nearby list
- **WHEN** a valid GPS fix (fresh or recent last-known hint) is applied
- **THEN** the map centers/zooms on the user's location, draws a distinct user-position marker (with accuracy indicator when available), and shows the top-3 nearby stations sorted by km distance

#### Scenario: Nearby row previews on map
- **WHEN** the user taps a station row in the map's nearby-stations list
- **THEN** the map centers/highlights that station and shows its existing preview card; activating Open details commits it through the existing station selection/recents flow

#### Scenario: Nearby list and preview card cooperate
- **WHEN** the preview card is open while nearby results exist
- **THEN** the preview card remains usable and closing it returns to the map/nearby results without losing the last fix in memory

#### Scenario: Map-center nearest remains available
- **WHEN** the map menu is opened
- **THEN** the existing map-center nearest action remains available as a fallback and does not trigger a device location request

#### Scenario: GPS errors stay actionable on the map
- **WHEN** positioning permission is denied/revoked, Positioning is disabled/unavailable, a source is unavailable, the request times out without a hint, or station metadata is empty
- **THEN** the map shows an in-app actionable message with Retry and never blocks manual map/search or crashes
