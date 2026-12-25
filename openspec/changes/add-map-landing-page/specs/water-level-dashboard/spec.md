# Spec Delta

## MODIFIED Requirements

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
