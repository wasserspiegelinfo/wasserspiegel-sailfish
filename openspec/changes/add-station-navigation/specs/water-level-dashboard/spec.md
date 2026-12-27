## ADDED Requirements

### Requirement: Dashboard navigates to upstream and downstream main-flow stations

The station dashboard SHALL show visible upstream and downstream navigation buttons driven by the current summary's main-flow same-water neighbor IDs, SHALL move to an available neighbor in place through the existing station-selection flow without adding a new page-stack entry, and SHALL disable a direction when the current station's summary has no valid neighbor for it.

#### Scenario: Middle station navigates both directions
- **WHEN** the current station summary provides valid upstream and downstream same-water neighbor IDs
- **THEN** both navigation buttons are enabled, and tapping upstream selects the upstream station and updates the dashboard to show that station

#### Scenario: River endpoints disable missing direction
- **WHEN** the current station summary has no upstream neighbor or no downstream neighbor
- **THEN** the missing direction's button is disabled while the available direction remains usable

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
- **THEN** previous station readings, graph, gauge context, and navigation links are cleared to unavailable/empty, and navigation buttons are disabled until the new summary links arrive

#### Scenario: Offline cached neighbor remains navigable
- **WHEN** the device is offline and the selected neighbor has a cached base-scoped summary
- **THEN** the cached neighbor dashboard and its navigation links load without network access; a neighbor without cached data shows the existing error/unavailable state without stale previous-station values

#### Scenario: Neighbor missing on server follows existing clearing behavior
- **WHEN** a summary request for the neighbor returns a genuine station-not-found error
- **THEN** the app clears the invalid selection, removes saved station settings, closes the dashboard back to the map landing page, and shows the pick-station prompt without demo data

#### Scenario: Cross-water branches are not traversed
- **WHEN** a station summary includes cross-water primary neighbor IDs or extra `connections` entries
- **THEN** dashboard navigation uses only the main-flow same-water neighbor IDs and does not follow cross-water branch connections

#### Scenario: Navigation controls are localized and accessible
- **WHEN** the dashboard is displayed in German locale or with accessibility enabled
- **THEN** upstream/downstream are icon-only arrow buttons with distinct left/right icons, translated German accessible names/tooltips, non-color directional distinction, and touch-target-friendly native Sailfish sizing, and a legacy-pending or loading state disables them safely
