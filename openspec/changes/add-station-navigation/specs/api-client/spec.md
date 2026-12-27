## ADDED Requirements

### Requirement: Summary maps and caches main-flow navigation links

The client SHALL parse optional `upstream_same_water_station_id` and `downstream_same_water_station_id` from the summary `station` object, expose them through the bridge as unavailable when absent/invalid, and round-trip them through the base-scoped summary cache without failing summaries for missing, null, malformed, or legacy values.

#### Scenario: Summary maps valid main-flow neighbors
- **WHEN** a station summary returns slug IDs in `station.upstream_same_water_station_id` and `station.downstream_same_water_station_id`
- **THEN** the mapped station metrics expose both IDs for upstream/downstream navigation

#### Scenario: Missing or null navigation fields are unavailable
- **WHEN** the summary omits the navigation fields, returns explicit `null`, or returns empty/whitespace strings
- **THEN** the summary still parses successfully and the affected neighbor is reported as unavailable rather than causing an error

#### Scenario: Malformed or legacy neighbor IDs are rejected
- **WHEN** a navigation field contains path/query characters, an invalid ID, a non-string shape, or a legacy UUID including uppercase/mixed-case forms
- **THEN** the affected neighbor is treated as unavailable, the rest of the summary still maps, and no request is issued with that invalid/legacy ID

#### Scenario: Cached navigation links round-trip
- **WHEN** a summary with present and absent navigation links is stored and loaded from the cache for the same normalized API base
- **THEN** present links are preserved and absent links remain unavailable

#### Scenario: Older cached summary without navigation fields loads
- **WHEN** a scoped cached summary written before navigation fields existed is loaded
- **THEN** loading succeeds with both navigation links unavailable instead of treating the cache as corrupt

#### Scenario: Navigation links cross the native bridge
- **WHEN** mapped summary metrics are converted for the C++ controller
- **THEN** the two main-flow neighbor IDs are available to the controller with a clear unavailable representation for missing values
