# river-view Specification

## Purpose
Defines the River view page, per-water overview fetch/cache/validation, origin-to-mouth station list, map-preview and dashboard entry actions, offline/error states, and row navigation to station dashboards.

## Requirements

### Requirement: River view shows one river ordered origin to mouth

The app SHALL provide a dedicated River view page that loads `GET /api/v1/waters/{water}/overview?period=P10D` and renders the canonical water name and retained active stations in exact API order (origin to mouth), without reordering or embedding the map. Omit finite negative-`km` stations only when `latest` is null; keep gauges with readings and missing/non-finite-km rows. Counts and tallies use retained rows.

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

### Requirement: River view navigation preserves origin and dashboard stack

The app SHALL open River view from the map preview card and station dashboard without changing selection, and SHALL open a River view row through the existing selection flow while preserving origin Back behavior and avoiding stale duplicate dashboard entries.

#### Scenario: Opening from map preserves map state without committing selection
- **WHEN** the user activates River view from a map station preview
- **THEN** River view opens for the previewed station's non-empty water, the saved last station/recents are unchanged, and Back returns to the map with viewport and preview preserved

#### Scenario: Opening from dashboard preserves selected station
- **WHEN** the user activates River view from the station dashboard
- **THEN** River view opens for the current station's water, the selected station and its dashboard state stay intact behind it, and Back returns to that dashboard

#### Scenario: Selecting a row from a map-originated River view
- **WHEN** the user taps a station row in a River view opened from the map
- **THEN** that station is committed through the selection flow (saved last station, recents dedupe/cap, favorites/quick access/cover, cache-first dashboard refresh), its dashboard opens, and Back returns to the River view for the same river

#### Scenario: Selecting a row from a dashboard-originated River view
- **WHEN** the user taps a station row in a River view opened from a station dashboard
- **THEN** that station is committed and the existing dashboard below River view updates in place when River view pops, without leaving the old station's dashboard beneath a duplicate dashboard

#### Scenario: Missing station from a River view selection uses existing recovery
- **WHEN** opening a selected station from River view results in a genuine station-not-found error
- **THEN** existing missing-station clearing returns to the map landing page and pops any River/dashboard pages above it as required by the existing dashboard recovery behavior

#### Scenario: Nested River pages restore their own requested river
- **WHEN** the user opens River A → station dashboard → changes to station B from the picker → opens River B, then navigates Back to River A
- **THEN** each page restores its own exact requested water on activation: River A reloads/restores A from matching cache/freshness rather than showing B's rows or stale state from another river

#### Scenario: Base swap while River page is covered restores safely
- **WHEN** the API base changes while a River page is covered by another page, and the user later returns to it
- **THEN** the page clears/does not show old-base rows, reloads its requested water from the new base cache or reports a miss/error/refreshed result without sending another base's data or cache key

#### Scenario: Covered River page ignores app foreground resume
- **WHEN** River B is the active visible page, hidden River A remains below it in the stack, and the app is backgrounded then resumed
- **THEN** only active River B runs its restore/freshness check; hidden River A ignores the app-wide resume event and does not replace or invalidate B's rows/request; when River A later becomes active, it restores A's requested water

### Requirement: River view shows loading, cached, empty, unknown, and error states

River view SHALL show loading and cached/offline freshness, treat known water with zero active stations as valid empty, treat 404 `water not found` as river-not-found without clearing selection, and show wrong-route 404 as a page-local configuration error without changing global `needsConfig` or selection.

#### Scenario: Cached river renders offline
- **WHEN** the device is offline and a base-scoped cache exists for the requested river
- **THEN** River view shows the cached order/statuses with a cached/offline freshness notice and a refresh failure does not blank the screen

#### Scenario: Known river without active stations
- **WHEN** the API returns the canonical water with `stations: []`
- **THEN** River view shows the river header and an explicit no-active-stations state rather than a parse/network error

#### Scenario: Unknown river is reported without clearing selection
- **WHEN** the API returns HTTP 404 with a `water not found` error envelope for a requested river and no river data is displayed
- **THEN** River view shows a river-not-found/empty error state, the selected station/settings remain intact, and the error is not mislabeled as a configuration failure

#### Scenario: Wrong API route stays a page-local configuration error
- **WHEN** the river request returns HTTP 404 with a `route not found` error envelope on a server that lacks the endpoint but supports other app flows
- **THEN** River view treats it as a configuration/base-URL error localized to River view, preserves any displayed river data, and leaves selected station, map/dashboard state, and global `needsConfig` unchanged

#### Scenario: Overlapping 404 text does not misclassify the river error
- **WHEN** the server returns HTTP 404 with `water not found: route not found` or another message containing route/station keywords as the water name
- **THEN** River view reports river-not-found (`not_found`), not configuration or station-not-found, and does not clear the selected station

### Requirement: River view refreshes safely and discards stale responses

River view SHALL use cache-first one-hour overview freshness (fetch when missing or older than one hour), provide both a visible header refresh button and pull-down Refresh to force one refresh (disabled/skipped while loading), preserve displayed/cached data on failed refreshes without partial cache writes, and discard late completions after water or base changes.

#### Scenario: Fresh cache skips automatic fetch
- **WHEN** River view opens or is reactivated for its exact requested water with a matching cache entry fetched less than one hour ago and no forced refresh
- **THEN** cached rows render immediately without starting a network request; the visible refresh button and pull-down Refresh still force one

#### Scenario: Visible force-refresh button refreshes once
- **WHEN** the user activates the header refresh button (or pull-down Refresh) on fresh, loading, empty, error, or cached-offline River view states
- **THEN** the button is visible and enabled when idle, starts exactly one forced river-overview request even if cached data is fresh, is disabled/announced busy while loading, and duplicate activations while loading are ignored

#### Scenario: Stale cache or reactivation refreshes in the background
- **WHEN** River view opens or is reactivated for a water whose matching cache entry is missing, older than one hour, or has an invalid/future timestamp
- **THEN** cached rows (if present) render first and one background refresh starts without duplicating requests; returning from a covered page restores the page's own requested water before this freshness check

#### Scenario: Refresh failure preserves last river view
- **WHEN** a river refresh fails with network/timeout/server/rate-limit/parse/invalid-contract error while cached or displayed river data exists
- **THEN** the existing river data/order remains visible with freshness/error context, cache is not overwritten with partial/invalid data, and both the header refresh button and pull-down Refresh can retry

#### Scenario: No cache and failed load shows error/retry
- **WHEN** a river load fails without any matching cached data
- **THEN** River view shows an error/retry state with no rows from another river or server, and both the header refresh button and pull-down Refresh can retry

#### Scenario: River change or base swap clears stale state
- **WHEN** River view is opened for another water or the API base changes while a river request is in flight
- **THEN** the previous river's rows are cleared/replaced, the stale completion is discarded, and a late response from another river/server cannot update the page or cache

### Requirement: River view follows Sailfish Silica patterns, accessibility, and localization

River view SHALL use native Sailfish Silica page, header/list/row, pull-down menu, theme padding/colors, and touch-target conventions without fake chrome or Material cards; controls (including the visible refresh button) SHALL be assistive-operable, portrait-only, and translated to German with zero `unfinished` markers.

#### Scenario: Native Sailfish presentation in both themes
- **WHEN** River view is inspected on the target phone in both Sailfish themes
- **THEN** it uses native Silica page/header/list/pull-down patterns and theme styling with readable contrast and no fake status bar or Material card grid

#### Scenario: Refresh button is assistive-operable
- **WHEN** the header refresh `IconButton` is activated through assistive controls or accessibility press action
- **THEN** it carries `Accessible.role: Button`, `Accessible.name`, `Accessible.focusable: true`, and `Accessible.onPressAction` invoking the same guarded refresh action as click/tap, with translated English/German labels

#### Scenario: Accessible and localized
- **WHEN** River view is used in German locale or with assistive controls
- **THEN** labels, statuses, refresh/back/action controls, and accessibility names are translated/meaningful, touch targets meet platform sizing, and no untranslated placeholders remain

#### Scenario: Documentation and release metadata
- **WHEN** the change is released
- **THEN** README documents the river endpoint, ordering, offline cache/error behavior and navigation entry points; About changelog/version and RPM version/changelog match the release convention (`0.10.0`/`0.10` if following `0.9`); and the build leaves both translation catalogs clean
