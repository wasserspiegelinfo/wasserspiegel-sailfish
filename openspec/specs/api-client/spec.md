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
The client SHALL fetch `GET /api/v1/stations/{id}/summary?period=P10D` and map station metadata, nullable `latest`, optional `p1d`/`p3d`/`p7d` trends, and `observations` into the dashboard model; trend `value` fields are API-computed deltas and trend day bounds are parsed leniently.

#### Scenario: Summary with latest value and trends
- **WHEN** the API returns a summary containing `latest`, all three trend deltas, and observations
- **THEN** the mapped dashboard contains the latest value and measurement timestamp, the 1d/3d/7d change values, `cm` unit, and chronological history points in epoch milliseconds

#### Scenario: Summary without latest value or trends
- **WHEN** the API returns `latest: null`, an empty `trend` object, and an empty observations list
- **THEN** the dashboard represents the level as unavailable, each missing trend as unavailable, and has empty history without failing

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
