# api-client Specification

## Purpose
Defines how the app's Rust core communicates with the wasserspiegel-api public `/api/v1` endpoints, including request transport, response mapping, error classification, and offline cache safety.

## Requirements

### Requirement: Client uses unauthenticated HTTPS requests to the public v1 API
The client SHALL send public read requests without an `Authorization` header, require an `https://` base URL, normalize a trailing `/api/v1` base back to the service root, reject empty URLs, disallow redirects, and apply bounded timeouts.

#### Scenario: Station request has no bearer token
- **WHEN** the client fetches a station list or station summary
- **THEN** the outgoing request contains no `Authorization` header

#### Scenario: Non-HTTPS or empty base URL is rejected
- **WHEN** configuration supplies an empty base URL or a URL that does not start with `https://`
- **THEN** client creation or reconfiguration fails with a configuration error and no request is made

#### Scenario: Base URL ending in /api/v1 is normalized
- **WHEN** configuration supplies `https://api.wasserspiegel.info/api/v1/` as the base URL
- **THEN** the client treats it as `https://api.wasserspiegel.info` and requests `/api/v1/...` paths without duplication

#### Scenario: Redirects are rejected explicitly
- **WHEN** the server responds with an HTTP 3xx redirect or redirect following is attempted
- **THEN** the client returns an explicit unexpected-redirect error and does not follow the redirect

### Requirement: Station catalog pagination is strict and complete
The client SHALL request `GET /api/v1/stations?limit=200&offset=N` until unique stations reach `pagination.total`, deduplicating by station ID and capping page attempts; an empty/short page before the total is reached, no progress, or a mid-pagination HTTP error SHALL return an error rather than a partial catalog.

#### Scenario: Catalog requires multiple pages
- **WHEN** the API reports a total larger than 200 and returns complete pages of stations
- **THEN** the client requests successive offsets, deduplicates by station ID, and returns every station once without omissions

#### Scenario: Catalog with a short final page
- **WHEN** the final page contains the remaining stations and their count plus prior pages reaches `pagination.total`
- **THEN** paging stops and the complete catalog is returned

#### Scenario: Mid-pagination failure does not return a partial catalog
- **WHEN** a later page request fails with HTTP 429 or 5xx or network error
- **THEN** the client returns the error and does not cache or expose a partial station list

#### Scenario: Empty or short page before total is reached
- **WHEN** a page returns fewer stations than expected while the accumulated unique total is still below `pagination.total`, or a page makes no progress
- **THEN** the client returns an incomplete-catalog error instead of a partial list

#### Scenario: Page cap prevents unbounded paging
- **WHEN** the API keeps returning pages beyond the expected page count for the reported total
- **THEN** the client stops after the bounded page cap and returns an incomplete-catalog error

#### Scenario: Duplicate stations across pages
- **WHEN** a catalog sync between page requests causes a station to appear on two pages and another station to shift
- **THEN** the client deduplicates by ID and still requires the unique count to satisfy the reported total or fails as incomplete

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

### Requirement: API errors are mapped to stable categories
The client SHALL parse JSON error envelopes of the form `{"error": "..."}` and distinguish configuration, authentication, station-not-found, rate-limited, invalid-request, server, network, parse, and cache errors; JSON 404 bodies naming a missing route SHALL be treated as a configuration/base-URL error, not station-not-found.

#### Scenario: Unknown station returns station-not-found
- **WHEN** the server responds to a station request with HTTP 404 and a station-not-found error envelope
- **THEN** the client returns a station-not-found error carrying the server message

#### Scenario: Unknown route returns a configuration error
- **WHEN** the server responds to a station request with HTTP 404 and a `route not found` error envelope (for example because the base URL is wrong)
- **THEN** the client returns a configuration/invalid-route error and not a station-not-found error

#### Scenario: Rate limit returns 429
- **WHEN** the server responds with HTTP 429 and an error envelope
- **THEN** the client returns a rate-limited error that surfaces the server message to the user

#### Scenario: Invalid request returns 400
- **WHEN** the server responds with HTTP 400 and an error envelope
- **THEN** the client returns an invalid-request error distinct from configuration errors

#### Scenario: Non-JSON or empty error body
- **WHEN** the server responds with an error status and no parseable error envelope
- **THEN** the client still returns a categorized error containing the HTTP status code

#### Scenario: Stable error kind crosses the native bridge
- **WHEN** an error is returned from the Rust core to the C++ controller
- **THEN** the controller can determine the error category without matching human-readable message substrings

### Requirement: Cache formats are versioned and legacy cache entries are cleaned up
The cache SHALL store v2 API payloads with nullable values preserved as options and station external IDs retained, SHALL ignore and best-effort delete legacy Spin cache files on startup, and SHALL treat corrupt cache files as recoverable misses.

#### Scenario: Legacy cache files exist after upgrade
- **WHEN** the app starts with pre-migration station list or station metrics cache files
- **THEN** legacy files are ignored and removed best-effort and the app fetches fresh data

#### Scenario: Cached nullable values round-trip
- **WHEN** a station, latest value, location field, or trend is missing (NaN in memory)
- **THEN** writing and reading the v2 cache succeeds and restores the missing state without turning it into zero or failing deserialization

#### Scenario: Cached station catalog preserves external IDs
- **WHEN** the station catalog is cached and later loaded offline
- **THEN** each station's `external_ids` are preserved so legacy UUID selection can still be migrated offline

#### Scenario: Corrupt cache file
- **WHEN** a cached JSON file cannot be parsed
- **THEN** loading the cache returns a recoverable cache/not-found error and live fetching remains available

#### Scenario: Successful fetch refreshes cache
- **WHEN** a station list or station summary is fetched successfully
- **THEN** the client stores it in the new-format cache and later offline loads return it marked as cached

### Requirement: Client fetches the map overview with a fixed lookback period

The client SHALL fetch `GET /api/v1/map/overview?period=P90D` as an unauthenticated HTTPS request against the configured base URL, validate and map the overview response (including nullable/absent fields and status values) into the bridge model, and classify errors with the existing stable error kinds.

#### Scenario: Overview request is single and unauthenticated
- **WHEN** the app fetches the map overview
- **THEN** it sends one GET request to `/api/v1/map/overview?period=P90D` on the configured API base with no `Authorization` header and makes no per-station summary requests

#### Scenario: Overview response maps nullable and status fields
- **WHEN** the endpoint returns stations with full data and stations with missing latest, partial trends, missing stats, missing coordinates, or null datum
- **THEN** the mapped stations preserve every field, represent missing values as unavailable rather than zero/false, and retain the API's trend, level, and range status values

#### Scenario: Absent datum and unfamiliar status values are tolerated
- **WHEN** the deployed response omits the `datum` key or contains an unrecognized status value
- **THEN** parsing succeeds, missing datum means no qualifier/unknown datum, and unrecognized or absent statuses normalize to `unknown` rather than failing the whole payload

#### Scenario: Compressed overview response is decoded
- **WHEN** the endpoint responds with gzip content encoding
- **THEN** the HTTPS client decodes and parses the response normally and does not treat compression as a parse failure

#### Scenario: Overview request uses bounded timeouts
- **WHEN** the overview request exceeds the client's configured connect or global timeout
- **THEN** the request terminates with a network/timeout error categorized by the existing stable error kinds rather than hanging indefinitely

#### Scenario: Overview errors are categorized
- **WHEN** the overview request fails with HTTP 400, 404 route-not-found, 429, 5xx, redirect, network/timeout error, or invalid JSON
- **THEN** the client returns the corresponding stable error category (with route-not-found classified as a configuration/base-URL error kind) without clearing existing cached or in-memory overview data

#### Scenario: Configured API base is respected
- **WHEN** the user configured a custom valid HTTPS API base URL
- **THEN** the overview request uses that normalized base URL and does not fall back to the default host

### Requirement: Overview cache is versioned and preserves nullable data and freshness

The client SHALL store a complete successful overview response in a versioned cache entry retaining schema version, API base, `generated_at`, and fetch timestamp, preserve nullable values across cache round-trips, serve cached overview offline with freshness metadata, treat corrupt/incompatible/other-base caches as recoverable misses, and never overwrite complete cache with failed or invalid data.

#### Scenario: Nullable overview fields round-trip through cache
- **WHEN** an overview containing missing coordinates, missing datum, `latest: null`, empty or partial trends, and `stats: null` is written to and read from the cache
- **THEN** the reloaded overview is identical and missing values remain unavailable

#### Scenario: Cache exposes freshness metadata
- **WHEN** an overview is loaded from cache
- **THEN** the app can read the cached response's `generated_at`, schema version, API base, and fetch timestamp and knows the data came from cache

#### Scenario: Cache from another API base is a miss
- **WHEN** the configured API base differs from the API base stored in the cached overview envelope
- **THEN** the cached overview is ignored as a miss and a fresh fetch is required instead of showing another server's data

#### Scenario: Corrupt or incompatible overview cache is ignored
- **WHEN** the overview cache file cannot be parsed or has a missing/unsupported schema version
- **THEN** loading it returns a recoverable miss, live fetching remains available, and no partial overview is exposed

#### Scenario: Failed, timed-out, or invalid refresh keeps complete cache
- **WHEN** an overview refresh fails (including timeout/network/server error) or returns an invalid payload while a complete cached overview exists
- **THEN** the existing cached overview and displayed overview remain unchanged and the failed/invalid payload is not written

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

### Requirement: Summary maps and caches main-flow navigation links

The client SHALL parse optional `upstream_same_water_station_id` and `downstream_same_water_station_id` from the summary `station` object, expose them through the bridge as unavailable when absent/invalid, and round-trip them through the base-scoped summary cache without failing summaries for missing, null, malformed, or legacy values.

#### Scenario: Summary maps valid main-flow neighbors
- **WHEN** a station summary returns slug IDs in `station.upstream_same_water_station_id` and `station.downstream_same_water_station_id`
- **THEN** the mapped station metrics expose both IDs for upstream/downstream navigation

#### Scenario: Missing or null navigation fields are unavailable
- **WHEN** the summary omits the navigation fields, returns explicit `null`, or returns empty/whitespace strings
- **THEN** the summary still parses successfully and the affected neighbor is reported as unavailable rather than causing an error

#### Scenario: Malformed, self-linking, or legacy neighbor IDs are rejected
- **WHEN** a navigation field contains path/query characters, an invalid ID, a non-string shape, a self-link matching the station ID with different case, or a legacy UUID including uppercase/mixed-case forms
- **THEN** the affected neighbor is treated as unavailable, the other valid neighbor still maps, the rest of the summary still succeeds, and no request is issued with that invalid/legacy ID

#### Scenario: Mixed-case slug neighbor remains usable
- **WHEN** a navigation field contains a valid mixed-case slug different from the station ID
- **THEN** the neighbor remains mapped for navigation, with case-insensitive self-link checks and canonical-spelling lookup left to the selection layer

#### Scenario: Cached navigation links round-trip
- **WHEN** a summary with present, absent, and null navigation links is stored and loaded from the cache for the same normalized API base
- **THEN** present links are preserved and absent/null links remain unavailable

#### Scenario: Cache uses the same validation as the wire summary
- **WHEN** a cached summary contains one non-string or malformed navigation link and one valid navigation link
- **THEN** cache loading succeeds with the valid link usable and the bad link unavailable, without dropping the summary

#### Scenario: Older cached summary without navigation fields loads
- **WHEN** a scoped cached summary written before navigation fields existed is loaded
- **THEN** loading succeeds with both navigation links unavailable instead of treating the cache as corrupt

#### Scenario: Navigation links cross the native bridge
- **WHEN** mapped summary metrics are converted for the C++ controller
- **THEN** the two main-flow neighbor IDs are available to the controller with a clear unavailable representation for missing values

### Requirement: Client fetches per-water overview

The client SHALL fetch `GET /api/v1/waters/{water}/overview?period=P10D` as an unauthenticated HTTPS request against the configured base URL, percent-encode the water as one safe path segment, validate the response contract, reuse map-overview station semantics, and preserve API station order.

#### Scenario: Water overview request is public and correctly encoded
- **WHEN** the app fetches a river overview for a name containing spaces, non-ASCII characters, or punctuation
- **THEN** it sends one unauthenticated GET to `/api/v1/waters/<percent-encoded-water>/overview?period=P10D` on the configured base URL with bounded timeouts and no Authorization header

#### Scenario: Response maps optional fields and preserves order
- **WHEN** the API returns canonical `water`, valid `generated_at`, `period: "P10D"`, `unit: "cm"`, and stations with full, sparse, null, missing-coordinate, or missing-datum values in a given origin-to-mouth order
- **THEN** mapping succeeds with nullable values represented as unavailable, statuses passed through/normalized like map overview, canonical water retained, and the station array order unchanged

#### Scenario: Empty but valid water response
- **WHEN** the API returns a known canonical water with `stations: []`
- **THEN** the mapped response succeeds with an empty station list rather than a parse error

#### Scenario: 404 classification uses exact entity prefixes
- **WHEN** the API responds with HTTP 404 and an envelope error `water not found` or `water not found: ...`
- **THEN** the client returns the existing `not_found` error kind with the server message, not configuration or station-not-found
- **AND** `route not found`/`route not found: ...` returns a configuration error, `station not found`/`station not found: ...` remains station-not-found
- **AND** overlapping text such as `water not found: route not found` stays `not_found`, while `route not found: ...` stays configuration, proving classification does not match arbitrary substrings

#### Scenario: Validation rejects payloads outside the requested contract
- **WHEN** the response has an empty canonical water, an echoed water not Unicode-case-fold-equivalent to the trimmed request (for example `DONAU` for request `Rhein`), missing/invalid `generated_at`, `period` not `P10D`, `unit` not `cm`, missing stations array, an inactive returned station (`is_active != true`), a missing/empty/invalid station ID, a station `water` not matching the canonical echoed river, or invalid JSON
- **THEN** the client returns a parse/invalid-response error and does not publish or cache the payload
- **AND** fold-equivalent echo such as `STRASSE` -> canonical `Straße` is accepted while the exact requested cache key remains unchanged

### Requirement: Water overview cache is base- and exact-request-scoped

The client SHALL store complete successful water overviews in a versioned envelope scoped by normalized API base and exact trimmed requested water (case-sensitive), keeping canonical water separately with nullable values, timestamps, and order; mismatches/corruption are misses, failed/invalid refreshes keep complete cache, and writes are best-effort.

#### Scenario: Per-base and per-request cache round-trip
- **WHEN** a complete river overview is stored and later loaded with the same normalized API base and the exact same trimmed requested water
- **THEN** the reloaded overview is identical, marked cached, and retains canonical water, generated/fetch timestamps, nullable values, and station order

#### Scenario: Case-distinct waters do not share or evict cache
- **WHEN** the app caches results for exact requests `Rhein` and `RHEIN` (or `STRASSE` and `Straße`), including a switch from base A to base B and back to A
- **THEN** each request uses its own entry and filename/envelope scoping, case-distinct responses with different stations never overwrite or satisfy each other, and base A data remains intact when switching back

#### Scenario: Cache scoping and corruption are recoverable misses
- **WHEN** a cached river overview belongs to another API base or another requested water, has an unsupported/missing schema, key mismatch, or is corrupt
- **THEN** loading returns a recoverable miss rather than displaying another base/river's data or preventing a live fetch

#### Scenario: Failed, invalid, or malformed refresh keeps complete cache
- **WHEN** a river overview refresh fails (network/timeout/server/rate-limit/not-found/parse/invalid-contract) while a complete cached overview for that base/request exists
- **THEN** the cached overview remains unchanged and is not overwritten with partial, mismatched, or error data

#### Scenario: Cache write failure keeps live data
- **WHEN** cache persistence fails while a valid river overview was fetched
- **THEN** the live response is still exposed to the controller and the cache failure is logged best-effort
