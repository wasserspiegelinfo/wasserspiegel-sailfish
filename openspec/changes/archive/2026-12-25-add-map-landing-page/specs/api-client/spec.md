# Spec Delta

## ADDED Requirements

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
