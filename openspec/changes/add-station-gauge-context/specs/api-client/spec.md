# Spec Delta

## ADDED Requirements

### Requirement: Summary maps finite characteristic values and metadata

The client SHALL parse optional `characteristic_values` (missing, null, or array) into shortname, longname, unit, finite value, and optional metadata, preserving API order. Entries with empty shortname or missing/null/non-finite value SHALL be dropped without failing the summary, never defaulted to zero; an empty longname is allowed and the UI falls back to shortname.

#### Scenario: Full characteristic values map with metadata
- **WHEN** a summary contains `characteristic_values` entries with shortname, longname, unit, finite value, and optional `valid_from`, `timespan_start`, `timespan_end`, or `occurrences`
- **THEN** the model contains every valid entry in API order with all present metadata preserved

#### Scenario: Missing, null, or empty characteristic values
- **WHEN** a summary omits `characteristic_values`, returns `null`, or returns an empty array
- **THEN** parsing succeeds with an empty characteristic list and the rest of the summary still maps

#### Scenario: Invalid characteristic entries are dropped individually
- **WHEN** an array contains an entry with empty shortname, null/missing value, or non-finite value alongside valid entries
- **THEN** only invalid entries are dropped, valid entries remain in order, and the whole summary still succeeds

#### Scenario: Empty longname remains usable
- **WHEN** a characteristic entry has a valid shortname/value but an empty or missing longname
- **THEN** the entry is preserved with its empty longname and the UI can display the shortname without inventing a description

### Requirement: Summary passes server navigation state through

The client SHALL parse optional `navigation_state.state_mnw_mhw` and `state_nsw_hsw` from the server, normalize missing, null, empty, or unrecognized values to `unknown`, and never recompute navigation states locally from thresholds or observation freshness.

#### Scenario: Navigation state is passed through from server
- **WHEN** a summary returns `navigation_state` values `low`, `normal`, `high`, or `unknown`
- **THEN** the model exposes those server-computed states verbatim without recalculating them locally

#### Scenario: Missing or unrecognized navigation state
- **WHEN** `navigation_state` is missing, null, not an object, or contains an unrecognized/missing state value
- **THEN** the affected state maps to `unknown`

#### Scenario: No local threshold recomputation
- **WHEN** thresholds and latest values would classify differently from the server-provided navigation state
- **THEN** the app keeps the server state and does not override it with a client-side calculation

### Requirement: Station summary cache round-trips gauge context

The station summary cache SHALL be scoped to the normalized API base and SHALL persist and restore finite characteristic values with metadata and normalized navigation states. Scoped cached summaries missing these fields, or payloads with explicit null fields, SHALL load as empty characteristics and `unknown` navigation states instead of being treated as corrupt. Unscoped pre-scoping cache entries SHALL be ignored as a cache miss rather than restored for an arbitrary server.

#### Scenario: Cached gauge context round-trips
- **WHEN** a summary containing finite characteristic values with metadata and navigation states is cached and loaded offline for the same normalized API base
- **THEN** the round-trip restore preserves every characteristic value, its metadata, and both navigation states

#### Scenario: Legacy cached summary without gauge fields
- **WHEN** a scoped cached summary was written before characteristic values and navigation states existed
- **THEN** loading succeeds with an empty characteristic list and `unknown` navigation states

#### Scenario: Null or unknown cached gauge fields
- **WHEN** a cached summary contains explicit null arrays/states or unknown navigation states
- **THEN** cache loading succeeds and restores empty characteristics and `unknown` states rather than failing deserialization

#### Scenario: Cache is scoped to normalized API base
- **WHEN** a station summary was cached for one normalized API base and the configured base changes to another
- **THEN** loading that station from the new base is a cache miss, and the previous server's summary is not displayed
- **AND** old unscoped station summary files are ignored instead of treated as belonging to the current base
