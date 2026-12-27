## ADDED Requirements

### Requirement: Dashboard offers River view for the current station's water

The station dashboard SHALL show only the station name in its header (no river suffix) and SHALL offer a centered navigation-row action labeled with the selected station's non-empty river name that opens River view without changing selection, recents, or dashboard context. The action SHALL stay hidden/disabled for unknown water or pending legacy migration and preserve existing controls/accessibility.

#### Scenario: Open River view from dashboard
- **WHEN** the user activates the centered `RHEIN` river button on the dashboard of a station with water `RHEIN`
- **THEN** River view opens for `RHEIN`, the selected station and its dashboard state stay unchanged, and Back returns to the dashboard

#### Scenario: Dashboard header favors long station names
- **WHEN** a station with a long name such as `ZIEGELHAUSEN AMS` is shown
- **THEN** the header shows the station name without the ` / RIVER` suffix, and the river action still exposes the river name and accessible River view label

#### Scenario: Dashboard river action unavailable without water
- **WHEN** the station has no usable water or legacy selection migration is pending
- **THEN** the River view action is disabled or hidden and starts no river request

#### Scenario: Existing dashboard controls remain usable
- **WHEN** the River view action is added to the dashboard header/actions in portrait/German
- **THEN** upstream/downstream arrows, favorite star, pull-down menu, and touch targets remain usable and accessible with real German translations
