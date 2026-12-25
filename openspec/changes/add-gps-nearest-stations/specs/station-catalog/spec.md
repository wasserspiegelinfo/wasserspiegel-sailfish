# Spec Delta

## ADDED Requirements

### Requirement: Station picker offers a GPS nearby-stations action

The station picker SHALL provide a `Nearby stations (GPS)` PullDownMenu action that runs the explicit one-shot GPS lookup; after a fix it SHALL show up to three nearby stations sorted by km distance using cached or bundled station metadata, selecting a row SHALL commit the station and open the dashboard, manual search SHALL remain available and take precedence when typing, and errors SHALL show actionable messages with Retry while manual search/recents remain usable.

#### Scenario: Picker GPS action shows locating state
- **WHEN** the user activates Nearby stations (GPS) in the picker
- **THEN** a locating state is shown and the one-shot location lookup starts without requesting GPS when the picker simply opens

#### Scenario: Nearby list is sorted and selectable
- **WHEN** a valid fix yields nearby stations
- **THEN** the picker shows up to three distinct stations sorted by ascending km distance with distance labels, and tapping one commits the station and opens the dashboard using existing recents/settings behavior

#### Scenario: Manual search takes precedence
- **WHEN** the user types a query of at least two non-whitespace characters while nearby results are shown
- **THEN** local search results replace the nearby list, and clearing/re-running search can still use manual station selection offline

#### Scenario: Offline bundled fallback supports nearby results
- **WHEN** the station catalog is not yet fetched/cached but bundled station locations are available
- **THEN** the picker can still compute and show nearby stations from the bundled metadata

#### Scenario: Nearby errors keep manual picker usable
- **WHEN** GPS permission/service/timeout or station-metadata errors occur while using the picker
- **THEN** the picker shows an actionable in-app message with Retry and leaves search, recents, and manual selection usable
