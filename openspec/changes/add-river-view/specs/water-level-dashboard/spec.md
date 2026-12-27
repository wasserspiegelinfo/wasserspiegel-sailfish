## ADDED Requirements

### Requirement: Dashboard offers River view for the current station's water

The station dashboard SHALL offer a visible River view action for the selected station's non-empty water, opening the River view without changing the selected station, recents, or dashboard context so Back returns to the same dashboard. The action SHALL be disabled or hidden when water is unknown/while legacy migration is pending, SHALL not interfere with existing upstream/downstream/favorite/menu controls, and SHALL meet touch-target/accessibility/localization requirements.

#### Scenario: Open River view from dashboard
- **WHEN** the user activates River view on the dashboard of a station with water `RHEIN`
- **THEN** River view opens for `RHEIN`, the selected station and its dashboard state stay unchanged, and Back returns to the dashboard

#### Scenario: Dashboard river action unavailable without water
- **WHEN** the station has no usable water or legacy selection migration is pending
- **THEN** the River view action is disabled or hidden and starts no river request

#### Scenario: Existing dashboard controls remain usable
- **WHEN** the River view action is added to the dashboard header/actions in portrait/German
- **THEN** upstream/downstream arrows, favorite star, pull-down menu, and touch targets remain usable and accessible with real German translations
