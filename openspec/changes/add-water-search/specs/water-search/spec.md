## ADDED Requirements

### Requirement: Water search lists and filters catalog water names

The app SHALL derive distinct non-empty trimmed water names from the cached station catalog, show a few favorite/cold-start suggested waters before at least two trimmed characters are entered, and filter live by trimmed Unicode-casefold substring matching while preserving exact catalog spelling and deterministic alphabetical order. Search filtering itself SHALL make no network requests.

#### Scenario: Short query shows favorite and cold-start suggestions instead of all waters
- **WHEN** the water search page opens with no query (with or without favorites) and a loaded catalog containing duplicate, blank, and mixed-case water entries
- **THEN** the page shows a small `Suggested waters` list (up to a fixed limit) with distinct waters of favorite stations first and random distinct catalog waters filling remaining slots (also on cold start with no favorites), without listing all catalog waters or making network requests

#### Scenario: Suggested waters dedupe and preserve catalog spelling
- **WHEN** favorites reference the same water with different casing or duplicate entries, or a favorite water is absent from the catalog
- **THEN** suggested waters contain each catalog water once with exact catalog spelling, favorite priority is preserved, absent favorite waters are skipped, and random fillers avoid favorites/duplicates

#### Scenario: Live Unicode-aware substring filter
- **WHEN** the user types at least 2 characters of a partial water name with different casing or folding (for example `strasse` for `Straße`, or `rhein`)
- **THEN** matching waters appear alphabetically, non-matches are hidden, and the original exact catalog spelling is retained for selection; no network request is made while typing

#### Scenario: No matches
- **WHEN** the query matches no catalog water
- **THEN** the page shows an explicit no-matching-waters empty state without changing selection or starting requests

#### Scenario: Catalog loading, offline cache, and refresh
- **WHEN** the catalog cache is present offline or the catalog is still loading/refreshing
- **THEN** cached waters are searchable offline, a loading indicator is shown while no cached results exist, and a catalog error/retry or Reload water list action is available without fabricating water names

### Requirement: Water search opens River view without selecting a station

Selecting a water search result SHALL push River view for that exact water name without changing the selected station, recents, favorites, quick access, or cover, preserving the search page query/results and map state on Back.

#### Scenario: Select a small river without a map station
- **WHEN** the user searches for a small river and taps its result
- **THEN** River view opens for that water (fetching/caching only the water overview), the saved station/recents/favorites/cover stay unchanged, and Back returns to water search with the same query/results

#### Scenario: Full Back stack
- **WHEN** the user navigates Map → Search water → River view → station Dashboard and navigates Back
- **THEN** Back returns Dashboard → River view → Search water (same query) → Map with preserved map viewport/preview

#### Scenario: No per-station fetching before a row is opened
- **WHEN** water search is opened, filtered, and a river is opened
- **THEN** no station summary requests start until the user selects a station row inside River view

### Requirement: Water search follows Sailfish Silica accessibility and localization

Water search SHALL use native Sailfish Silica page/header/search/list controls with accessible result rows and real German translations for all new strings; catalogs SHALL remain clean after `lupdate`.

#### Scenario: Accessible localized controls
- **WHEN** water search is used in German locale or with assistive controls
- **THEN** the menu item/page title/placeholder/empty/loading/reload/result labels have real German translations, result rows are accessible/focusable with the full water name, and long names truncate visually without losing accessibility text

#### Scenario: Documentation and release metadata
- **WHEN** the change is released
- **THEN** README documents map Search water, catalog-derived alphabetical live filtering, offline catalog support, and navigation/Back behavior; About/RPM metadata bump to `0.11.0`/`0.11`; and the clean build leaves both translation catalogs unchanged
