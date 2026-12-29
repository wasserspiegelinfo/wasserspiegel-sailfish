## MODIFIED Requirements

### Requirement: River view shows one river ordered origin to mouth

The app SHALL provide a dedicated River view page for one waterway that loads `GET /api/v1/waters/{water}/overview?period=P10D` and renders the returned canonical water name and active stations with non-negative river kilometers in exact API order (origin to mouth) without reordering or displaying the full map. Stations with negative `km` values SHALL be omitted from live and cached River view results while missing/non-finite km stations remain listed in API order.

#### Scenario: River opens with canonical name and ordered station list
- **WHEN** the River view opens for a river such as `rhein` and the API echoes canonical `RHEIN` with stations ordered from origin to mouth
- **THEN** the page title shows `RHEIN`, the station count matches the returned active stations with non-negative km, and rows appear in the API order without client-side sorting

#### Scenario: Negative-km stations are omitted
- **WHEN** the API returns an active station with a negative km value (for example ELBE station `elbe-prelouc` with `km: -220.1` and `latest: null`)
- **THEN** that station is omitted from live and cached River view results, station counts, and header tallies, other stations keep their API order, and stations with missing/non-finite km remain listed per the existing behavior

#### Scenario: River direction and context are clear
- **WHEN** a River view has stations and data
- **THEN** the page shows an origin-to-mouth/upstream-to-downstream direction cue and header tally counts derived directly from API trend statuses, the API period/freshness context, and the generated timestamp separately from any individual station's measurement timestamp

#### Scenario: Header tally reflects API trend statuses
- **WHEN** the river stations include rising, stable, falling, unknown, and missing `trend_status` values
- **THEN** the header tally counts match the API trend-status counts (missing/unrecognized as unknown), the tally total equals the station count, and no status is reclassified from latest values or colors

#### Scenario: No map or per-station requests are made to render the list
- **WHEN** the River view loads a river overview
- **THEN** it renders the compact overview list without embedding the full map and makes no per-station summary requests until the user opens a station
