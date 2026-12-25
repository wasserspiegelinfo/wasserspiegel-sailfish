# favorite-stations Specification

## Purpose
Defines locally persisted favorite stations: visible star toggles on station surfaces, a dedicated favorites list page, legacy station ID migration, offline metadata-backed behavior, and safe handling of favorites whose station is no longer available.

## Requirements

### Requirement: Favorite toggles are available on station surfaces

The app SHALL provide a visible favorite toggle on the dashboard header for the selected station, on the map station preview card, and on picker station rows (search, nearby, and recent). Each tap SHALL add or remove that station from favorites, reflect the new state immediately on every surface, and toggle without committing selection, opening a dashboard, or closing the picker from a picker row.

#### Scenario: Add a favorite from the dashboard
- **WHEN** the user taps the unfilled star button on the dashboard header for the selected station
- **THEN** the station is added to favorites with its ID, name, and river, the star shows the filled state, and the station remains selected on the dashboard

#### Scenario: Remove a favorite from the map preview card
- **WHEN** the user taps the filled star button on the preview card for a station that is already a favorite
- **THEN** the station is removed from favorites, the star shows the unfilled state, and the preview card remains open without committing the station

#### Scenario: Toggle from a picker row without selecting
- **WHEN** the user taps the star button at the right edge of a station row in the picker
- **THEN** the station's favorite state toggles and the picker remains open with its query, results, and selection unchanged

#### Scenario: Favorite state stays synchronized across surfaces
- **WHEN** a station is favorited or unfavorited on one page and another surface showing that station is opened or already visible
- **THEN** the star on that other surface shows the current favorite state without requiring a restart or manual refresh

### Requirement: Favorites persist locally with station metadata

The app SHALL persist favorite records locally in its sandboxed settings, ordered with the most recently favorited first, storing station ID, name, and river in one record per station ID without coordinates, account credentials, or network calls. Stored favorites SHALL be validated on startup and saved explicitly so additions and removals survive restart.

#### Scenario: Favorites survive restarts
- **WHEN** the user favorites two stations and restarts the app
- **THEN** both favorites are loaded in most-recently-favorited-first order with their stored name and river metadata

#### Scenario: Re-favoriting moves a station to the front
- **WHEN** the user removes a station from favorites and adds it again
- **THEN** the station appears once at the front of favorites with no duplicate entry

#### Scenario: Removal persists across restarts
- **WHEN** the user removes a favorite and restarts the app
- **THEN** the removed station does not reappear in favorites or storage

#### Scenario: Malformed stored entries are ignored safely
- **WHEN** persisted favorite data contains a non-list value, non-map item, or entry without a usable station ID
- **THEN** the app ignores those malformed entries without crashing, keeps valid favorites, and normalizes the stored list on the next save

#### Scenario: Toggling and removal work offline without account state
- **WHEN** the device has no network or no backend account is configured
- **THEN** adding and removing favorites succeeds locally and no API request or account state is required

### Requirement: Legacy favorite IDs are migrated to slug IDs

The app SHALL migrate favorite IDs that use legacy PegelOnline UUIDs through the station catalog `external_ids` mapping using case-insensitive comparison, preferring `pegelonline` when multiple match. Resolved favorites SHALL replace the legacy ID with the slug ID and catalog metadata, preserve order, and deduplicate by resolved ID; non-legacy slug favorites SHALL never be removed by migration; unresolved legacy favorites SHALL be dropped only once a complete non-empty catalog is available.

#### Scenario: Legacy UUID favorite resolves
- **WHEN** a persisted favorite uses a legacy UUID that matches a catalog station's `external_ids`
- **THEN** the favorite is rewritten with that station's slug ID, name, and river and stays in its original order

#### Scenario: Legacy UUID matching is case-insensitive
- **WHEN** a persisted favorite contains an uppercase or mixed-case legacy UUID
- **THEN** the same catalog station resolves as for the lowercase UUID

#### Scenario: Resolved collisions deduplicate
- **WHEN** a legacy favorite and a slug favorite both resolve to the same catalog station ID, including case-variant slug IDs
- **THEN** the favorite list contains one record for that station in the earliest preserved position

#### Scenario: Unresolved legacy favorite is dropped after catalog load
- **WHEN** a complete non-empty station catalog is available from cache or a successful network fetch and contains no station whose `external_ids` include a persisted legacy favorite UUID
- **THEN** that legacy favorite is removed from favorites and persisted storage

#### Scenario: Missing slug favorite is not removed by migration
- **WHEN** a persisted favorite already uses a slug ID and the catalog does not contain that station
- **THEN** migration keeps the favorite in stored favorites and marks it unavailable instead of deleting it

### Requirement: Pending legacy favorite migration is safe

While the station catalog is unavailable, the app SHALL keep unresolved legacy UUID favorites out of the visible favorites list, map quick-access chips, and summary requests without overwriting persisted favorites, and SHALL keep non-legacy favorites visible and usable. It SHALL load or retry the catalog when required and persist resolved favorites once a catalog becomes available.

#### Scenario: Pending legacy favorite is hidden but kept
- **WHEN** the app starts with a legacy UUID favorite and no cached catalog is available
- **THEN** the legacy favorite is hidden from the favorites page and map strip, the stored favorite remains persisted, non-legacy favorites remain visible, and no summary request uses the legacy UUID

#### Scenario: Catalog load completes migration
- **WHEN** a complete non-empty station catalog later loads successfully
- **THEN** the pending legacy favorite is resolved or removed according to the migration rules and the updated favorites list is persisted

#### Scenario: Toggle with a legacy ID resolves through migration
- **WHEN** a favorite toggle is invoked for a legacy station ID
- **THEN** the app resolves it through the same catalog migration helper and stores the resolved slug record when a catalog is available, otherwise no unresolved legacy favorite is stored and no summary request uses the UUID

### Requirement: Unavailable favorites are kept and removable

The app SHALL NOT auto-delete stored slug favorites whose ID is absent from a loaded station catalog. It SHALL mark them unavailable only when a successful complete non-empty network catalog fetch omits their ID, keep stored metadata visible with a remove action, and return them to available if the ID reappears. When offline, when a fetch fails or returns empty/incomplete data, or before a network catalog load succeeds, favorites SHALL remain available from stored/cached/bundled metadata.

#### Scenario: Favorite absent from loaded catalog becomes unavailable
- **WHEN** a successful complete non-empty network station catalog fetch lacks a stored slug favorite ID
- **THEN** the favorite remains stored and visible as unavailable rather than being deleted

#### Scenario: Unavailable favorite can be removed
- **WHEN** the user activates remove on an unavailable favorite on the Favorites page or its map chip
- **THEN** the favorite is removed from storage and disappears from the list and map

#### Scenario: Offline or catalog failure does not mark favorites unavailable
- **WHEN** the app is offline, the network catalog load fails, or only cached catalog data exists
- **THEN** stored slug favorites remain available using cached/bundled/stored metadata and are not marked unavailable or removed

#### Scenario: Empty or incomplete network catalog is ignored for availability
- **WHEN** a network station catalog fetch returns zero stations or fails as incomplete
- **THEN** favorites are not marked unavailable, legacy favorites are not dropped, and previous stored/cached metadata remains usable

#### Scenario: Station returns and favorite becomes available again
- **WHEN** a favorite marked unavailable is present in a later successful complete non-empty network catalog fetch
- **THEN** it is shown as available again without re-favoriting

### Requirement: Favorites page lists and manages all favorites

The app SHALL provide a Favorites page reachable from the map PullDownMenu entry **Favorites** listing every visible favorite in stored order, including unavailable ones. Rows SHALL show name/river, allow removal always, open the dashboard on primary tap only when available, offer locate only for available favorites with finite coordinates in the current map display (returning to the map and centering/highlighting/previewing), show an empty state, and work offline.

#### Scenario: Map menu opens the favorites page
- **WHEN** the user selects **Favorites** from the map PullDownMenu
- **THEN** the Favorites page opens listing all favorites in stored order

#### Scenario: Primary row tap opens the dashboard
- **WHEN** the user taps the primary area of an available favorite row
- **THEN** that station is committed and its dashboard opens

#### Scenario: Removing from the favorites page updates the list
- **WHEN** the user activates remove on a favorite row
- **THEN** the favorite is removed from storage and the list updates immediately without leaving the page

#### Scenario: Unavailable row is disabled for opening but remains removable
- **WHEN** a favorite row is marked unavailable
- **THEN** primary tap does not open its dashboard, the row shows its unavailable state, and its remove action still works

#### Scenario: Locate from the favorites page centers the station
- **WHEN** the user activates locate on an available favorite whose station has finite coordinates in the current map data (`appController.mapStations` / MapPage station lookup)
- **THEN** the app returns to the map, centers and highlights that station, and opens its preview card

#### Scenario: Locate is unavailable without coordinates or when unavailable
- **WHEN** a favorite's station has missing/non-finite coordinates, is absent from current map data, or the favorite is marked unavailable
- **THEN** its locate action is hidden or disabled while its remove action remains available

#### Scenario: Empty favorites page is clear
- **WHEN** the user opens the Favorites page with no visible favorites
- **THEN** an explicit empty-state message is shown and no stale favorite rows remain

### Requirement: Favorite controls are accessible and localized

The app SHALL present favorite controls with native Sailfish Silica styling and touch-target sizing, SHALL convey selected state with a non-color shape/icon difference as well as an accessible label or tooltip, and SHALL provide real German translations for all new favorites strings.

#### Scenario: Favorite state is distinguishable without color
- **WHEN** a favorite control is shown in filled or unfilled state
- **THEN** the state is distinguishable by its filled/outline star symbol or label as well as color, with an accessible name describing add or remove

#### Scenario: German locale shows translated favorites UI
- **WHEN** the app runs in German locale and the user views favorite controls, the Favorites page, or remove/unavailable messages
- **THEN** all new strings are displayed in translated German rather than untranslated placeholders

#### Scenario: Picker row controls remain usable
- **WHEN** a picker row has both distance text and a star button
- **THEN** the star button meets the touch-target size, does not overlap name/distance content, and taps on the row and the star remain independently usable
