# Spec Delta

## MODIFIED Requirements

### Requirement: Station search matches name, river, and ID locally

The app SHALL filter the loaded station catalog by case-insensitive substring match over station name, river/water, and station ID, returning at most 50 matches, and SHALL only search when the trimmed query has at least two characters.

#### Scenario: Search by river and city
- **WHEN** the user searches `mannheim rhein`
- **THEN** the list includes the Mannheim/Rhein station from the cached catalog

#### Scenario: Search is case-insensitive and Unicode-aware
- **WHEN** the user searches a station with different case or Unicode characters such as an umlaut
- **THEN** matching stations are returned

#### Scenario: Query too short
- **WHEN** the user enters fewer than two non-whitespace characters
- **THEN** search returns no results and the picker shows nearby GPS results when available and the query is empty, otherwise recent stations remain shown

#### Scenario: Search works offline
- **WHEN** the station catalog is loaded from cache and network requests fail
- **THEN** searching still returns matching stations

## ADDED Requirements

### Requirement: Station picker shows a visible GPS locate button

The station picker SHALL show a visible GPS locate icon button beside the search field using the same icon as the map GPS button, without starting location acquisition on page open.

#### Scenario: Picker GPS button is visible and recognisable
- **WHEN** the station picker opens
- **THEN** a GPS icon button matching the map GPS button is visible beside the search field and no location acquisition starts

#### Scenario: Picker GPS icon starts the lookup
- **WHEN** the user taps the visible picker GPS icon with any active search query
- **THEN** the query is cleared, a locating state with Cancel is shown, and the explicit one-shot lookup starts

### Requirement: Station picker offers a GPS nearby-stations action

The station picker SHALL also provide a `Nearby stations (GPS)` PullDownMenu action that clears any active search query and starts the explicit one-shot lookup; after a fix it SHALL show up to three nearby stations sorted by km distance when the trimmed query is empty, selecting a row SHALL commit/open the dashboard, and errors SHALL show actionable Retry guidance while search/recents remain usable.

#### Scenario: Picker GPS action clears query and shows locating state
- **WHEN** the user activates Nearby stations (GPS) in the picker (even with an active search query)
- **THEN** the query is cleared, a locating state with Cancel is shown, and the one-shot lookup starts without GPS on picker open

#### Scenario: Nearby list is sorted and selectable
- **WHEN** a valid fix yields nearby stations and the trimmed query is empty
- **THEN** the picker shows up to three distinct stations sorted by ascending km distance with distance labels, and tapping one commits the station and opens the dashboard using existing recents/settings behavior

#### Scenario: Manual search takes precedence
- **WHEN** the user types a query of at least two non-whitespace characters while nearby results are shown
- **THEN** local search results replace the nearby list; a one-character query follows the existing query-too-short rule and manual selection remains available offline

#### Scenario: Whitespace query is treated as empty
- **WHEN** the query contains only whitespace characters while nearby results exist
- **THEN** the trimmed query is empty, so the nearby results remain shown instead of triggering a search

#### Scenario: Locating or error UI is not hidden by empty placeholder
- **WHEN** the picker list has zero rows while locating or showing a GPS error
- **THEN** the locating/error state remains visible and the generic empty-search ViewPlaceholder does not cover it

#### Scenario: Offline bundled fallback supports nearby results
- **WHEN** the station catalog is not yet fetched/cached but bundled station locations are available
- **THEN** the picker can still compute and show nearby stations from bundled metadata

#### Scenario: Nearby errors keep manual picker usable
- **WHEN** GPS permission/service/timeout or station-metadata errors occur while using the picker
- **THEN** the picker shows actionable in-app guidance with Retry and leaves search, recents, and manual selection usable

#### Scenario: Back/normal picker navigation is unchanged
- **WHEN** the picker was opened from Dashboard or Map and the user navigates back normally
- **THEN** the existing pop/replace navigation behavior is preserved and no picker lookup moves/recenters the map
