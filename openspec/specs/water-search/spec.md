# water-search Specification

## Purpose
Defines catalog-derived water search from the map pull-down menu: distinct catalog water names, favorite-first/cold-start suggestions for short queries, local Unicode case-folded substring filtering, page-local catalog outcome states, and opening River view without changing the selected station.

## Requirements

### Requirement: Water search lists and filters catalog water names

The app SHALL derive distinct non-empty trimmed water names from the cached station catalog, show a small favorite/cold-start `Suggested waters` list for queries shorter than two trimmed characters, and filter locally by trimmed Unicode-case-folded substring for queries of at least two characters, preserving exact catalog spelling and deterministic alphabetical order. Typing SHALL be local-only and SHALL NOT initiate catalog fetches or retries.

#### Scenario: Short or blank query shows suggestions instead of all waters
- **WHEN** the page has query `""`, `" R "`, or any query with fewer than two trimmed characters, with or without favorites, and a usable catalog is available after the page-open/cache/refresh lifecycle
- **THEN** it shows a `Suggested waters` list capped at 5 total (favorite-station waters first, then random distinct catalog waters filling remaining slots, including cold start with no favorites), never the full catalog list, and typing itself makes no network request

#### Scenario: Short query without a usable catalog
- **WHEN** the page opens with a short/blank query while the catalog is still loading or failed/unavailable with no cache
- **THEN** it shows the page-local loading or catalog error+Reload state instead of fabricated suggestions, and typing does not trigger new fetches or retries

#### Scenario: Suggestions resolve favorites by station ID and keep distinct spellings
- **WHEN** favorites reference duplicate station IDs, stations on the same water, an absent station, or a case-distinct water spelling (`Rhein` vs `RHEIN`)
- **THEN** suggestions resolve favorite station IDs against the current catalog rows and use those rows' exact water names, preserve favorite order up to the 5-item cap, skip absent favorites, dedupe repeated exact water names without merging genuinely distinct catalog spellings, and random fillers exclude listed waters

#### Scenario: Suggestions keep their seed per page instance
- **WHEN** the user clears the query or returns from River view with an unchanged catalog
- **THEN** the random fillers for that page instance keep the same per-page seed and do not reroll; a new page open may reroll

#### Scenario: Live Unicode-aware substring filter is local-only
- **WHEN** the user types at least 2 trimmed characters (for example `strasse` for `Straße`, `rhein`, or after a failed catalog load)
- **THEN** matching waters appear alphabetically, non-matches are hidden, exact catalog spelling is retained for selection, and no network request or automatic retry occurs while typing

#### Scenario: No matches
- **WHEN** a 2+ character query is evaluated against an available catalog and matches no water
- **THEN** the page shows an explicit no-matching-waters empty state without changing selection or starting requests; without an available catalog it shows loading or catalog error+Reload instead

#### Scenario: Dedicated catalog outcome and base-change invalidation
- **WHEN** the catalog cache is present offline, loading/stale-refreshing, fails with cached data, fails with no cache and then succeeds after explicit Reload, or the API base changes while the page is covered
- **THEN** cached waters remain searchable offline; a settled catalog outcome is observable independently of shared station-summary error/loading state; stale-cache failure keeps cached results with page-local error/retry; Reload success clears failure and publishes results; base-change invalidation clears old-base results and the page reflects/reloads the current base's catalog when active/Back without publishing stale generations

### Requirement: Water search opens River view without selecting a station

Selecting a water search result SHALL push River view for that exact water name without changing the selected station, recents, favorites, quick access, or cover, preserving the search page query/seed/results and map state on Back. Water search and River view SHALL NOT initiate per-station summary requests for their rows before a River view station row is selected; existing catalog-completion legacy migration refresh behavior remains unchanged.

#### Scenario: Select a small river without a map station
- **WHEN** the user searches for a small river and taps its result
- **THEN** River view opens for that water (fetching/caching only the water overview), the saved station/recents/favorites/cover stay unchanged, and Back returns to water search with the same query/suggestions/results

#### Scenario: Full Back stack
- **WHEN** the user navigates Map → Search water → River view → station Dashboard and navigates Back
- **THEN** ordinary Back returns Dashboard → River view → Search water (same query/seed/results) → Map with preserved map viewport/preview; if the API base changed while covered, search preserves its query/seed, uses only the new base's catalog, and the existing map reset/preview rules apply

#### Scenario: No feature-initiated per-station summary requests
- **WHEN** water search is opened, filtered, and a river is opened before selecting a station row inside River view
- **THEN** water search and River view initiate no per-station summary requests for their rows; existing background legacy-selection migration refresh behavior is unchanged

### Requirement: Water search follows Sailfish Silica accessibility and localization

Water search SHALL use native Sailfish Silica page/header/search/list controls with accessible result rows operable by touch and `Accessible.onPressAction`, preserve SearchField focus while results update, and provide real German translations for all UI labels including `Suggested waters`; catalog water names render verbatim and catalogs remain clean after `lupdate`.

#### Scenario: Accessible localized controls
- **WHEN** water search is used in German locale or with assistive controls
- **THEN** menu item/page title/placeholder/Suggested waters/empty/loading/reload/result labels have real German translations, catalog water names remain verbatim, result rows are accessible/focusable with the full water name, assistive activation opens the exact water through the same guarded action as touch, SearchField keeps focus while results change, and long names truncate visually without losing accessibility text

#### Scenario: Documentation and release metadata
- **WHEN** the change is released
- **THEN** README documents map Search water, catalog-derived alphabetical live filtering, favorite/random suggestions, offline catalog support, navigation/Back behavior and no selection change; About/RPM metadata bump to `0.11.0`/`0.11`; and the clean build leaves both translation catalogs unchanged
