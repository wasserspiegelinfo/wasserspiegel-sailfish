## MODIFIED Requirements

### Requirement: Dashboard data is fetched from the summary endpoint
The client SHALL fetch `GET /api/v1/stations/{id}/summary?period=P10D` and map station metadata, nullable `latest`, optional `p1d`/`p3d`/`p7d` trends, normalized `water_level.datum`, and `observations` into the dashboard model; trend `value` fields are API-computed deltas and trend day bounds are parsed leniently.

#### Scenario: Summary with latest value and trends
- **WHEN** the API returns a summary containing `latest`, all three trend deltas, and observations
- **THEN** the mapped dashboard contains the latest value and measurement timestamp, the 1d/3d/7d change values, `cm` unit, chronological history points in epoch milliseconds, and the normalized datum

#### Scenario: Summary without latest value or trends
- **WHEN** the API returns `latest: null`, an empty `trend` object, and an empty observations list
- **THEN** the dashboard represents the level as unavailable, each missing trend as unavailable, and has empty history without failing

#### Scenario: Summary datum variants are normalized
- **WHEN** a summary reports `datum: "normalnull"`, `datum: "gauge"`, `datum: null`, or omits the `datum` key
- **THEN** the mapped datum is respectively `normalnull`, `gauge`, or empty for null/absent values without failing parsing

#### Scenario: Trend objects omit optional bounds
- **WHEN** a trend object contains `value` but omits `start_at` or `end_at`
- **THEN** parsing succeeds and the delta value is still mapped

#### Scenario: Payload without observations field
- **WHEN** a summary payload lacks the `observations` field or contains an empty array
- **THEN** the client maps an empty history without failing

#### Scenario: Station ID validation accepts slugs and UUID syntax
- **WHEN** a station ID contains path separators, query characters, fragments, whitespace, or exceeds 128 characters
- **THEN** the client rejects it with a configuration error before building a URL

#### Scenario: UUID-shaped ID is syntactically valid but classified as legacy
- **WHEN** a persisted ID matches the `8-4-4-4-12` hex UUID pattern
- **THEN** station-ID syntax validation allows the characters but the higher-level migration logic classifies it as a legacy ID rather than a current slug

### Requirement: Station summary cache round-trips gauge context

The station summary cache SHALL be scoped to the normalized API base and persist/restore characteristic values, navigation states, and datum. Scoped cached payloads missing these fields or carrying explicit nulls SHALL load as empty characteristics, `unknown` states, and empty datum rather than failing. Unscoped pre-scoping cache entries SHALL be ignored as misses.

#### Scenario: Cached gauge context round-trips
- **WHEN** a summary containing finite characteristic values with metadata, navigation states, and a normalized datum is cached and loaded offline for the same normalized API base
- **THEN** the round-trip restore preserves every characteristic value, its metadata, both navigation states, and the datum

#### Scenario: Legacy cached summary without gauge fields
- **WHEN** a scoped cached summary was written before characteristic values, navigation states, and datum existed
- **THEN** loading succeeds with an empty characteristic list, `unknown` navigation states, and empty datum

#### Scenario: Null or unknown cached gauge fields
- **WHEN** a cached summary contains explicit null arrays/states, unknown navigation states, or missing/null datum
- **THEN** cache loading succeeds and restores empty characteristics, `unknown` states, and empty datum rather than failing deserialization

#### Scenario: Cache is scoped to normalized API base
- **WHEN** a station summary was cached for one normalized API base and the configured base changes to another
- **THEN** loading that station from the new base is a cache miss, and the previous server's summary is not displayed
- **AND** old unscoped station summary files are ignored instead of treated as belonging to the current base
