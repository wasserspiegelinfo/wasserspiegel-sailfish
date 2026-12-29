## MODIFIED Requirements

### Requirement: River view shows one river ordered origin to mouth

The app SHALL provide a dedicated River view page for one waterway that loads `GET /api/v1/waters/{water}/overview?period=P10D` and renders the returned canonical water name and active stations in exact API order (origin to mouth) without reordering or displaying the full map. Stations with a finite negative `km` value and no latest metric (`latest: null`) SHALL be omitted from live and cached River view results; valid gauges with a latest metric, and stations with missing/non-finite km, SHALL remain. Station counts and header tallies SHALL be computed over retained rows.

#### Scenario: River opens with canonical name and ordered station list
- **WHEN** the River view opens for a river such as `rhein` and the API echoes canonical `RHEIN` with stations ordered from origin to mouth
- **THEN** the page title shows `RHEIN`, the station count matches the returned active stations retained by the display filter, and rows appear in the API order without client-side sorting

#### Scenario: Negative-km stations without a metric are omitted
- **WHEN** the API returns an active station with a finite negative km value and no latest metric (for example ELBE `elbe-prelouc` with `km: -220.1`, `is_collectable: false`, `latest: null`, or OHRE `ohre-louny` with `km: -61.4`, `latest: null`)
- **THEN** that station is omitted from live and cached River view results, station counts, and header tallies, other stations keep their API order, and retained missing/non-finite km rows remain listed

#### Scenario: Negative-km gauges with a reading are preserved
- **WHEN** the API returns a valid collectable gauge with a negative km value and a latest metric (for example LAHN `lahn-marburg` at `km: -38.7` with a 216 cm reading, or `lahn-giessen-klarwerk` at `km: -3.2` with a 296 cm reading)
- **THEN** the gauge remains listed with its API order, level, trend, status, and km value

#### Scenario: Filtered-empty river is shown as empty
- **WHEN** all stations returned for a water are omitted by the display filter (for example OHRE's single negative-km station with no metric)
- **THEN** River view shows the explicit empty state `No stations to display` with the header count `0 stations displayed` and hides the empty tally rail/legend

#### Scenario: River direction and context are clear
- **WHEN** a River view has stations and data
- **THEN** the page shows an origin-to-mouth/upstream-to-downstream direction cue and header tally counts derived directly from API trend statuses over retained rows, the API period/freshness context, and the generated timestamp separately from any individual station's measurement timestamp

#### Scenario: Header tally reflects API trend statuses
- **WHEN** the river stations include rising, stable, falling, unknown, and missing `trend_status` values
- **THEN** the header tally counts match the API trend-status counts over retained rows (missing/unrecognized as unknown), the tally total equals the retained station count, and no status is reclassified from latest values or colors

#### Scenario: No map or per-station requests are made to render the list
- **WHEN** the River view loads a river overview
- **THEN** it renders the compact overview list without embedding the full map and makes no per-station summary requests until the user opens a station

### Requirement: River view displays compact station status from the API

Each station row SHALL show the station name, finite km, a plain trend-status-colored rail circle matching the header tally colors, latest level/unit/datum, and API 24 h trend (`p1d`, latest minus prior UTC day mean) with the `24 h trend` label under the station name to the left of the signed change value, with explicit unavailable placeholders for missing values, no local status recomputation, and no separate visual status text line.

#### Scenario: Full station row renders
- **WHEN** a river station has latest value, finite km, API `p1d` trend, `trend_status`, and datum
- **THEN** the row shows station name and right-aligned level on the first line, `24 h trend` under the station name to the left of the signed API delta on the second line, km and a circle colored by the API `trend_status` matching the header tally (neutral/unknown when unavailable)

#### Scenario: Sparse or missing station values remain neutral
- **WHEN** a retained river station has `latest: null`, missing trends, or missing km (this includes negative-km rows that have a latest metric)
- **THEN** the affected row fields/circle show unavailable/neutral placeholders and the station remains listed at its API position

#### Scenario: Status meaning stays accessible without visual clutter
- **WHEN** a station row is rendered or inspected with assistive controls
- **THEN** a compact right-aligned combined legend/tally labels the colored circles Rising/Stable/Falling/Unknown with counts, the `Origin → Mouth` direction label sits on its own line below (leaving room for a future order-swap affordance), the API trend/level/range statuses remain available from the header tally and the row's accessible description, the status color is supplemental to the signed numeric delta and text, and contrast remains readable in both Sailfish themes

#### Scenario: Rail endpoints do not claim the last gauge is at the mouth
- **WHEN** the API returns ordered stations ending with a gauge upstream of the river mouth, or retained active stations with missing/non-finite km sorted last
- **THEN** the rail draws origin/downstream direction markers without inventing a "Mouth · km <last>" label, places missing-km rows in API order at the end, and never reorders rows or synthesizes km values
