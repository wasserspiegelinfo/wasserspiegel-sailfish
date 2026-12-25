# Spec Delta

## ADDED Requirements

### Requirement: Client fetches the map overview with a fixed lookback period

The client SHALL fetch `GET /api/v1/map/overview?period=P90D` as an unauthenticated HTTPS request against the configured base URL, validate and map the overview response (including nullable fields and status values) into the bridge model, and classify errors with the existing stable error kinds.

#### Scenario: Overview request is single and unauthenticated
- **WHEN** the app fetches the map overview
- **THEN** it sends one GET request to `/api/v1/map/overview?period=P90D` on the configured API base with no `Authorization` header and makes no per-station summary requests

#### Scenario: Overview response maps nullable and status fields
- **WHEN** the endpoint returns stations with full data and stations with missing latest, stats, trends, coordinates, or datum
- **THEN** the mapped stations preserve every field, represent missing values as unavailable rather than zero/false, and retain the API's trend, level, and range status values verbatim

#### Scenario: Overview errors are categorized
- **WHEN** the overview request fails with HTTP 400, 404 route-not-found, 429, 5xx, redirect, network error, or invalid JSON
- **THEN** the client returns the corresponding stable error category (with route-not-found classified as a configuration error) without clearing existing cached or in-memory overview data

#### Scenario: Configured API base is respected
- **WHEN** the user configured a custom valid HTTPS API base URL
- **THEN** the overview request uses that normalized base URL and does not fall back to the default host

### Requirement: Overview cache is versioned and preserves nullable data and freshness

The client SHALL store a complete successful overview response in a versioned cache entry retaining `generated_at` and fetch timestamp, preserve nullable values across cache round-trips, serve cached overview offline with freshness metadata, treat corrupt/incompatible caches as recoverable misses, and never overwrite complete cache with failed or invalid data.

#### Scenario: Nullable overview fields round-trip through cache
- **WHEN** an overview containing missing coordinates, missing datum, `latest: null`, empty trends, and `stats: null` is written to and read from the cache
- **THEN** the reloaded overview is identical and missing values remain unavailable

#### Scenario: Cache exposes freshness metadata
- **WHEN** an overview is loaded from cache
- **THEN** the app can read the cached response's `generated_at` and fetch timestamp and knows the data came from cache

#### Scenario: Failed or invalid refresh keeps complete cache
- **WHEN** an overview refresh fails or returns an invalid payload while a complete cached overview exists
- **THEN** the existing cached overview and displayed overview remain unchanged and the invalid payload is not written

#### Scenario: Corrupt or incompatible overview cache is ignored
- **WHEN** the overview cache file cannot be parsed or uses an incompatible cache version
- **THEN** loading it returns a recoverable miss, live fetching remains available, and no partial overview is exposed
