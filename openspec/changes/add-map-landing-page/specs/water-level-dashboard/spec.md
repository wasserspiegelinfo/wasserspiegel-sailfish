# Spec Delta

## MODIFIED Requirements

### Requirement: Cover and dashboard share migrated values

The active cover SHALL display the latest level and 24 h trend from the same migrated dashboard state and indicate offline cache usage consistently with the dashboard.

#### Scenario: Cover shows current reading
- **WHEN** the dashboard has a latest value and 24 h trend
- **THEN** the cover shows the rounded level in `cm`, the signed 24 h delta, and the offline label only when data came from cache

#### Scenario: Selection cleared after missing station
- **WHEN** the selected station is cleared as missing or unresolvable
- **THEN** the app shows the map landing page with a pick-station hint instead of opening a demo-data dashboard, and the cover shows the non-station placeholder rather than stale readings
