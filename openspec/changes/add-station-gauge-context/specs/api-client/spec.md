# Spec Delta

## ADDED Requirements

### Requirement: Summary maps characteristic values and navigation state

The client SHALL parse `characteristic_values` from station summaries into shortname, longname, unit, value, and optional valid-from/timespan/occurrence metadata, preserving API order and tolerating a missing or empty array. It SHALL also parse optional `navigation_state` strings, normalize absent or unrecognized states to `unknown`, and never recompute navigation states locally.

#### Scenario: Full characteristic values map with metadata
- **WHEN** a summary contains `characteristic_values` entries with shortname, longname, unit, value, and optional `valid_from`, `timespan_start`, `timespan_end`, or `occurrences`
- **THEN** the dashboard-facing model contains every entry in API order with all present metadata preserved

#### Scenario: Missing or empty characteristic values
- **WHEN** a summary omits `characteristic_values` or returns an empty array
- **THEN** the mapped model contains an empty characteristic list without failing the summary load

#### Scenario: Navigation state is passed through from server
- **WHEN** a summary returns `navigation_state` values `low`, `normal`, `high`, or `unknown` for `state_mnw_mhw` and `state_nsw_hsw`
- **THEN** the model exposes those server-computed states verbatim without recalculating them from thresholds

#### Scenario: Missing or unrecognized navigation state
- **WHEN** `navigation_state` is absent or contains an unrecognized value
- **THEN** the affected state is mapped to `unknown`

### Requirement: Station summary cache round-trips gauge context

The station summary cache SHALL persist and restore characteristic values with their metadata and the normalized navigation state. Legacy cached summaries missing these fields SHALL load successfully as empty characteristic values and unknown navigation states instead of being treated as corrupt.

#### Scenario: Cached gauge context round-trips
- **WHEN** a summary containing characteristic values with metadata and navigation states is cached and loaded offline
- **THEN** the loopback restore preserves every characteristic value, its metadata, and both navigation states

#### Scenario: Legacy cached summary without gauge fields
- **WHEN** a cached summary was written before characteristic values and navigation states were added to the model
- **THEN** loading succeeds with an empty characteristic list and `unknown` navigation states

#### Scenario: Cached navigation state includes unknown values
- **WHEN** a cached summary has unknown or missing navigation states
- **THEN** cache round-trip restores them as `unknown` rather than failing deserialization
