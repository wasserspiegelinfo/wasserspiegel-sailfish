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
- **THEN** search returns no results and recent stations remain shown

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
