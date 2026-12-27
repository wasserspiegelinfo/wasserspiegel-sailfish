## ADDED Requirements

### Requirement: Client fetches per-water overview

The client SHALL fetch `GET /api/v1/waters/{water}/overview?period=P10D` as an unauthenticated HTTPS request against the configured base URL, percent-encode the water as one safe path segment, validate the canonical water/timestamps/unit/stations, reuse map-overview station semantics, and preserve API station order.

#### Scenario: Water overview request is public and correctly encoded
- **WHEN** the app fetches a river overview for a name containing spaces, non-ASCII characters, or punctuation
- **THEN** it sends one unauthenticated GET to `/api/v1/waters/<percent-encoded-water>/overview?period=P10D` on the configured base URL with bounded timeouts and no Authorization header

#### Scenario: Response maps optional fields and preserves order
- **WHEN** the API returns canonical `water`, `generated_at`, `period`, `unit`, and stations with full, sparse, null, missing-coordinate, or missing-datum values in a given origin-to-mouth order
- **THEN** mapping succeeds with nullable values represented as unavailable, statuses passed through/normalized like map overview, canonical water retained, and the station array order unchanged

#### Scenario: Empty but valid water response
- **WHEN** the API returns a known canonical water with `stations: []`
- **THEN** the mapped response succeeds with an empty station list rather than a parse error

#### Scenario: Water-not-found is distinct from route-not-found and station-not-found
- **WHEN** the API responds with HTTP 404 and a `water not found` envelope
- **THEN** the client returns the existing `not_found` error kind with the server message, not configuration or station-not-found
- **AND** a 404 `route not found` envelope still returns a configuration error and a `station not found` envelope remains station-not-found

#### Scenario: Validation rejects malformed overview payloads
- **WHEN** the response has an empty canonical water, missing/invalid `generated_at`, empty `unit`, missing stations array, or invalid JSON
- **THEN** the client returns a parse/invalid-response error and does not publish or cache the payload

### Requirement: Water overview cache is base- and water-scoped

The client SHALL store complete successful water overviews in a versioned envelope scoped by normalized API base and folded requested water, keeping canonical water, nullable values, timestamps, and order; mismatches or corruption are misses, failed/invalid refreshes keep complete cache, and writes are best-effort.

#### Scenario: Per-base and per-water cache round-trip
- **WHEN** a complete river overview is stored and later loaded with the same normalized API base and requested water (including different letter case matching the same canonical water)
- **THEN** the reloaded overview is identical, marked cached, and retains canonical water, generated/fetch timestamps, nullable values, and station order

#### Scenario: Cache scoping and corruption are recoverable misses
- **WHEN** a cached river overview belongs to another API base or another water, has an unsupported/missing schema, or is corrupt
- **THEN** loading returns a recoverable miss rather than displaying another base/river's data or preventing a live fetch

#### Scenario: Failed or invalid refresh keeps complete cache
- **WHEN** a river overview refresh fails (network/timeout/server/rate-limit/not-found/parse) while a complete cached overview for that base/water exists
- **THEN** the cached overview remains unchanged and is not overwritten with partial or error data

#### Scenario: Cache write failure keeps live data
- **WHEN** cache persistence fails while a valid river overview was fetched
- **THEN** the live response is still exposed to the controller and the cache failure is logged best-effort
