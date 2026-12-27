## ADDED Requirements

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
