## MODIFIED Requirements

### Requirement: Dashboard displays the latest summary reading
The dashboard SHALL populate the current level, unit, datum, station metadata, and measurement timestamp from the summary's `station` and `water_level` fields, SHALL display unavailable placeholders when `latest` is `null`, SHALL qualify the level with `above NN` only when the normalized datum is `normalnull`, and SHALL keep measurement time separate from fetch time.

#### Scenario: Latest observation exists
- **WHEN** the summary response contains `water_level.latest` with a timestamp and value in centimeters
- **THEN** the dashboard shows the latest value with the `cm` unit and displays the latest measurement timestamp in its measurement field

#### Scenario: Normalnull datum is qualified on dashboard and cover
- **WHEN** the summary reports `water_level.datum: "normalnull"` and a latest value
- **THEN** the dashboard hero and active cover label the rounded level with its unit followed by the localized `above NN` qualifier, matching the map card

#### Scenario: Gauge or absent datum stays plain
- **WHEN** the summary reports `datum: "gauge"`, `datum: null`, or omits `datum`
- **THEN** the dashboard hero and active cover show the level with its unit and no datum qualifier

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
- **THEN** level, datum, trends, river distance, history, and timestamp are reset to unavailable/empty rather than showing the previous station or `0 cm`

### Requirement: Cover and dashboard share migrated values

The active cover SHALL display the latest level, datum qualifier, and 24 h trend from the same migrated dashboard state and indicate offline cache usage consistently with the dashboard, including on map-root launches with a saved station.

#### Scenario: Cover shows current reading
- **WHEN** the dashboard has a latest value and 24 h trend
- **THEN** the cover shows the rounded level with its `cm` unit and datum qualifier matching the dashboard, the signed 24 h delta, and the offline label only when data came from cache

#### Scenario: Saved station launch still updates cover
- **WHEN** the app launches with a saved station on the map root landing page
- **THEN** cached/live data loading for that saved station still updates the cover level and 24 h trend without opening the dashboard over the map

#### Scenario: Selection cleared after missing station
- **WHEN** the selected station is cleared as missing or unresolvable
- **THEN** the app shows the map landing page with a pick-station hint (closing any open dashboard), does not show demo/sample data, and the cover shows the non-station placeholder rather than stale readings
