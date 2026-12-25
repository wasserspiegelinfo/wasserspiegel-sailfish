# Spec Delta

## MODIFIED Requirements

### Requirement: Unresolvable or unknown station selection is cleared

When resolution shows that a selected station no longer exists after catalog lookup or a summary request returns a genuine station-not-found error, the app SHALL clear the invalid selection, stop retrying it, and direct the user to choose a station from the map landing page/search instead of showing demo data.

#### Scenario: Slug ID no longer exists
- **WHEN** a station summary request returns a station-not-found error for the selected slug ID
- **THEN** the app clears the selected station, removes the saved station settings, shows the map landing page with a pick-station prompt instead of demo data, and closes an open dashboard back to the map

#### Scenario: Legacy UUID has no catalog match
- **WHEN** the station catalog loads and contains no station with the persisted legacy UUID in `external_ids`
- **THEN** the app clears the saved selection and prompts the user on the map landing page to choose a station instead of repeatedly requesting an invalid ID

#### Scenario: Wrong API base returns route-not-found
- **WHEN** a summary request returns a 404 route-not-found error because the configured base URL is wrong
- **THEN** the app reports a configuration/API-URL error and does not clear the persisted station selection
