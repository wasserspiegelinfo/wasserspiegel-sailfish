## ADDED Requirements

### Requirement: Dashboard navigates to upstream and downstream main-flow stations

The station dashboard SHALL show visible upstream and downstream navigation buttons driven by the current summary's main-flow same-water neighbor IDs, SHALL move to an available neighbor in place through the existing station-selection flow without adding a new page-stack entry, and SHALL disable a direction when the current station's summary has no valid neighbor for it.

#### Scenario: Middle station navigates both directions
- **WHEN** the current station summary provides valid upstream and downstream same-water neighbor IDs
- **THEN** both navigation buttons are enabled, and tapping upstream or downstream selects that neighbor and updates the dashboard to show that station

#### Scenario: River endpoints or self-links disable missing direction
- **WHEN** the current station summary has no upstream neighbor, no downstream neighbor, or a self-link (case-insensitive)
- **THEN** the missing/self-linked direction's button is disabled while a valid other direction remains usable

#### Scenario: Older servers or cached summaries disable navigation
- **WHEN** the summary comes from an older server or old cached payload without main-flow navigation fields
- **THEN** the dashboard still renders and both navigation buttons are disabled until a summary with navigation links loads

#### Scenario: Navigation stays on the same page
- **WHEN** the user moves to a neighboring station from a dashboard opened from the map
- **THEN** the new station replaces the displayed station in place with no extra page pushed, and Back returns to the preserved map viewport and preview

#### Scenario: Neighbor move reuses selection persistence and recents
- **WHEN** the user moves to a neighboring station
- **THEN** the neighbor becomes the saved last station and the first recent entry with duplicate removal and the three-entry cap, favorite/quick-access state and cover update for that station, and existing offline cache-first then refresh loading applies

#### Scenario: Navigation clears previous station state while loading
- **WHEN** a neighbor station is selected and its summary is loading
- **THEN** previous station readings, graph, gauge context, and navigation links are cleared to unavailable/empty, navigation buttons are disabled while loading and legacy-pending, and the controller rejects calls for loading/legacy-pending states or targets that are no longer current links

#### Scenario: Cached neighbor links become actionable after refresh settles
- **WHEN** a cached neighbor summary loads first and its background refresh then succeeds, fails, or times out
- **THEN** the cached links become actionable when loading clears, and remain usable after an offline failed/timed-out refresh while the cached summary stays displayed; a superseded completion cannot change the selected station or links

#### Scenario: Offline cached neighbor remains navigable
- **WHEN** the device is offline and the selected neighbor has a cached base-scoped summary
- **THEN** the cached neighbor dashboard, labels, and navigation links load without network access; a neighbor without cached data shows the existing error/unavailable state without stale previous-station values

#### Scenario: Cache-only neighbor keeps saved and recent metadata after restart
- **WHEN** a neighbor with unknown catalog metadata is first opened offline using only its cached summary and the app restarts
- **THEN** the saved last station and matching recent entry have name/river filled from the base-scoped cache without overwriting known metadata, and a later successful refresh reconciles canonical fetched metadata

#### Scenario: Neighbor ID comparison uses canonical spelling
- **WHEN** the neighbor ID or loaded metadata differs in letter case from the current station ID or catalog/map ID
- **THEN** self-link and recent-station checks compare case-insensitively, recents do not duplicate the station, and the next summary request uses the catalog/map canonical ID spelling when available

#### Scenario: Neighbor missing on server returns to map from any origin
- **WHEN** a summary request for the neighbor returns a genuine station-not-found error while the dashboard is open from the map or Favorites, or becomes active after another page was on top
- **THEN** the app clears the invalid selection, removes saved station settings, returns to the existing map landing page (popping non-map pages above it), and shows the pick-station prompt without demo data

#### Scenario: Different-base swap resets links; same-base test preserves them
- **WHEN** a connection test succeeds for a different normalized API base
- **THEN** displayed navigation links reset until a fresh summary for the new server loads; when the normalized API base is unchanged, the current station and links remain and an in-flight same-base fetch stays valid

#### Scenario: Cross-water branches are not traversed
- **WHEN** a station summary includes cross-water primary neighbor IDs or extra `connections` entries
- **THEN** dashboard navigation uses only the main-flow same-water neighbor IDs and does not follow cross-water branch connections

#### Scenario: Navigation controls are localized and accessible
- **WHEN** the dashboard is displayed in German locale or with accessibility enabled
- **THEN** upstream/downstream are icon-only arrow buttons with distinct left/right icons, translated German accessible names/tooltips, non-color directional distinction, and touch-target-friendly native Sailfish sizing, and a legacy-pending or loading state disables them safely
