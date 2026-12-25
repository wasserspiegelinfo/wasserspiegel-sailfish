# water-level-dashboard Specification

## Purpose
Defines the behavior of the station dashboard, trend graph, and cover after switching to the new station summary API, including latest reading, trends, history periods, missing data, and offline fallback.

## Requirements

### Requirement: Dashboard displays the latest summary reading
The dashboard SHALL populate the current level, unit, station metadata, and measurement timestamp from the summary's `station` and `water_level.latest` fields, SHALL display unavailable placeholders when `latest` is `null`, and SHALL keep measurement time separate from fetch time.

#### Scenario: Latest observation exists
- **WHEN** the summary response contains `water_level.latest` with a timestamp and value in centimeters
- **THEN** the dashboard shows the latest value with the `cm` unit and displays the latest measurement timestamp in its measurement field

#### Scenario: No observations exist for the station
- **WHEN** the summary response contains `water_level.latest: null` and no observations (for example a deactivated or non-collectable station)
- **THEN** the dashboard shows an unavailable level and trend placeholders without an error

#### Scenario: Station metadata uses nested location
- **WHEN** the summary response contains station location fields
- **THEN** the river distance is shown from `location.km` when present and shown as unavailable when `km` is `null`

#### Scenario: Measurement time and fetch time differ
- **WHEN** the latest measurement is older than the successful fetch time
- **THEN** the "Last measurement" display uses the measurement timestamp while offline/fetched display information uses the fetch time

#### Scenario: Switching stations clears stale values
- **WHEN** the user selects a different station while its data is loading
- **THEN** level, trends, river distance, history, and timestamp are reset to unavailable/empty rather than showing the previous station or `0 cm`

### Requirement: Trends are shown only when the API provides them
The dashboard SHALL show 24 h, 3 d, and 7 d deltas from `water_level.trend.p1d`, `p3d`, and `p7d` respectively as provided by the API, and SHALL display each missing trend as an unavailable placeholder.

#### Scenario: All trends provided
- **WHEN** the summary response includes `p1d`, `p3d`, and `p7d` trend objects
- **THEN** each delta is displayed with its sign and the `cm` unit and colored by direction without recomputing the trend locally

#### Scenario: Some trends omitted
- **WHEN** the summary response omits one or more trend fields
- **THEN** the omitted deltas are shown as unavailable while present deltas render normally

### Requirement: History graph supports 24 h, 3 d, and 10 d windows
The dashboard SHALL use the summary's observation history to render the trend graph for 24 h, 3 d, and 10 d periods, mapping observation timestamps to epoch milliseconds and preserving chronological order, slicing, and downsampling behavior.

#### Scenario: Ten-day history is rendered
- **WHEN** a station has 10 days of 15-minute observations and the user selects the 10 d period
- **THEN** the graph displays a downsampled chronological series covering the most recent observations with endpoints preserved

#### Scenario: Period switch recomputes graph
- **WHEN** the user selects a different graph period
- **THEN** the graph is recomputed from the already loaded observation history without requiring another network request

#### Scenario: Insufficient history
- **WHEN** the station has fewer than two observation points
- **THEN** the graph area remains empty without crashing or showing stale points from a previous station

### Requirement: Dashboard falls back to cache when offline
The app SHALL write successful dashboard payloads to a versioned cache, including nullable values and measurement time, and SHALL show cached data marked as offline when a refresh fails and no fresh data can be loaded.

#### Scenario: Refresh fails with valid cached dashboard
- **WHEN** the user refreshes and the network request fails while a new-format cached dashboard exists
- **THEN** the app displays the cached data with the offline indicator and does not clear the screen

#### Scenario: Cached dashboard contains missing values
- **WHEN** a cached dashboard has no latest value, missing trends, or missing location coordinates
- **THEN** offline loading succeeds and shows the unavailable placeholders instead of failing or showing zero

#### Scenario: Refresh succeeds after offline display
- **WHEN** a later refresh succeeds
- **THEN** fresh data replaces cached data, the offline indicator clears, and the cache is updated

#### Scenario: Legacy cached dashboard is ignored
- **WHEN** only a legacy Spin-format cached dashboard exists for the station
- **THEN** the app treats it as unavailable rather than displaying incompatible data

### Requirement: Cover and dashboard share migrated values

The active cover SHALL display the latest level and 24 h trend from the same migrated dashboard state and indicate offline cache usage consistently with the dashboard, including on map-root launches with a saved station.

#### Scenario: Cover shows current reading
- **WHEN** the dashboard has a latest value and 24 h trend
- **THEN** the cover shows the rounded level in `cm`, the signed 24 h delta, and the offline label only when data came from cache

#### Scenario: Saved station launch still updates cover
- **WHEN** the app launches with a saved station on the map root landing page
- **THEN** cached/live data loading for that saved station still updates the cover level and 24 h trend without opening the dashboard over the map

#### Scenario: Selection cleared after missing station
- **WHEN** the selected station is cleared as missing or unresolvable
- **THEN** the app shows the map landing page with a pick-station hint (closing any open dashboard), does not show demo/sample data, and the cover shows the non-station placeholder rather than stale readings
