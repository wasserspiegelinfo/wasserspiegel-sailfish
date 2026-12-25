# station-catalog Specification

## Purpose
Covers station discovery and selection in the Sailfish station picker: loading and caching the station catalog, searching it locally, remembering recent choices, and migrating selections from legacy UUID IDs to new API slug IDs.

## Requirements

### Requirement: Station catalog loads from cache first then network
The app SHALL use the cached station catalog when available, refresh it asynchronously from the API when not cached or when the cache is older than 24 hours, and keep the station picker usable offline from cached data.

#### Scenario: Cache hit on picker load
- **WHEN** the station picker opens and a fresh new-format cached station catalog exists
- **THEN** stations are available immediately without waiting for a network request

#### Scenario: Stale cache refreshes in background
- **WHEN** the station picker opens with a cached catalog older than 24 hours
- **THEN** cached stations are shown immediately and a background refresh replaces the catalog without clearing the list

#### Scenario: First run with empty cache
- **WHEN** the station picker opens and no cache exists
- **THEN** the app fetches the full paginated catalog asynchronously and shows a loading indicator until it completes

#### Scenario: Offline fetch failure with cache
- **WHEN** the network refresh fails while a cached catalog exists
- **THEN** the cached catalog remains available for search and selection and the error is reported without discarding the list

#### Scenario: Offline fetch failure without cache
- **WHEN** the network fetch fails and no cached catalog exists
- **THEN** the picker shows an error and can retry via the existing reload action

#### Scenario: Partial fetch does not replace cached catalog
- **WHEN** a paginated catalog refresh fails partway through
- **THEN** the previous complete cached catalog and in-memory list remain unchanged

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

### Requirement: Recent stations are remembered
The app SHALL record the selected station as most recent, deduplicate by station ID, keep at most three entries, and persist them across restarts using the new slug ID.

#### Scenario: Selecting a station updates recent list
- **WHEN** the user selects a station
- **THEN** it is placed first in the recent list, duplicates of the same ID are removed, and the list is capped at three entries

#### Scenario: Recent entry references new slug IDs
- **WHEN** a station is selected after migration
- **THEN** the stored recent entry contains its new slug ID, name, and river

### Requirement: Legacy UUID station selection is migrated to a slug ID
When the persisted selected station or a recent station uses a legacy PegelOnline UUID, the app SHALL resolve it using the catalog's `external_ids` mapping before any summary request, without sending the UUID to the summary endpoint.

#### Scenario: Legacy UUID matches catalog external ID
- **WHEN** the persisted station ID is a legacy UUID and the station catalog contains a station whose `external_ids` includes that UUID
- **THEN** the app replaces the persisted station ID with that station's slug ID, updates name and river metadata, and refreshes the dashboard with the new ID

#### Scenario: Legacy UUID in recent stations
- **WHEN** recent station entries contain legacy UUID IDs and the catalog has matching external IDs
- **THEN** the recent entries are rewritten with the matching slug IDs or removed when unresolved

#### Scenario: Legacy UUID waits for catalog when offline
- **WHEN** the persisted station ID is a legacy UUID and the station catalog cannot be loaded yet
- **THEN** the app keeps the saved legacy selection, skips cache loading and summary requests for it, and retries the migration when the catalog becomes available

#### Scenario: Recent legacy UUID is not selectable before resolution
- **WHEN** the picker shows recent entries containing an unresolved legacy UUID
- **THEN** those entries are hidden or disabled and selection never triggers a summary request with the UUID

### Requirement: Unresolvable or unknown station selection is cleared

When resolution shows that a selected station no longer exists after catalog lookup or a summary request returns a genuine station-not-found error, the app SHALL clear the invalid selection, stop retrying it, and direct the user to choose a station from the map landing page/search instead of showing demo data.

#### Scenario: Slug ID no longer exists
- **WHEN** a station summary request returns a station-not-found error for the selected slug ID
- **THEN** the app clears the selected station, removes the saved station settings, shows the map landing page with a pick-station prompt instead of demo data, and closes an open dashboard back to the map

#### Scenario: Legacy UUID has no catalog match
- **WHEN** the station catalog loads and contains no station with the persisted legacy UUID in `external_ids`
- **THEN** the app clears the saved selection and prompts the user on the map landing page to choose a station instead of repeatedly requesting an invalid ID

#### Scenario: Wrong API base returns route-not-found
- **WHEN** a summary request returns a 404 route-not-found error because the configured base URL is wrong
- **THEN** the app reports a configuration/API-URL error and does not clear the persisted station selection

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
