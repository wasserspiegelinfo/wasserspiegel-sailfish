# water-level-dashboard Specification

## Purpose
Defines the behavior of the station dashboard, trend graph, and cover after switching to the new station summary API, including latest reading, trends, history periods, missing data, and offline fallback.

## Requirements

### Requirement: Dashboard displays the latest summary reading
The dashboard SHALL populate the current level, unit, datum, station metadata, and measurement timestamp from the summary's `station` and `water_level` fields, SHALL display unavailable placeholders when `latest` is `null`, SHALL qualify the level with `above NN` only when the normalized datum is `normalnull`, and SHALL keep measurement time separate from fetch time.

#### Scenario: Latest observation exists
- **WHEN** the summary response contains `water_level.latest` with a timestamp and value in centimeters
- **THEN** the dashboard shows the latest value with the `cm` unit and displays the latest measurement timestamp in its measurement field

#### Scenario: Normalnull datum is qualified on dashboard and cover
- **WHEN** the summary reports `water_level.datum: "normalnull"` and a latest value
- **THEN** the dashboard hero and active cover label the rounded level with its unit followed by the localized `above NN` qualifier, matching the map card

#### Scenario: Gauge or absent datum stays plain
- **WHEN** the summary reports `datum: "gauge"`, `datum: null`, or omits `datum`
- **THEN** the dashboard hero and active cover show the level with its unit and no datum qualifier

#### Scenario: No observations exist for the station
- **WHEN** the summary response contains `water_level.latest: null` and no observations (for example a deactivated or non-collectable station)
- **THEN** the dashboard shows an unavailable level and trend placeholders without an error

#### Scenario: Station metadata uses nested location
- **WHEN** the summary response contains station location fields
- **THEN** the river distance is shown from `location.km` when present and shown as unavailable when `km` is `null`

#### Scenario: Measurement time and fetch time differ
- **WHEN** the latest measurement is older than the successful fetch time
- **THEN** the "Last measurement" display uses the measurement timestamp while offline/fetched display information uses the fetch time

#### Scenario: Switching stations clears stale values
- **WHEN** the user selects a different station while its data is loading
- **THEN** level, datum, trends, river distance, history, and timestamp are reset to unavailable/empty rather than showing the previous station or `0 cm`

### Requirement: Trends are shown only when the API provides them
The dashboard SHALL show 24 h, 3 d, and 7 d deltas from `water_level.trend.p1d`, `p3d`, and `p7d` respectively as provided by the API, and SHALL display each missing trend as an unavailable placeholder.

#### Scenario: All trends provided
- **WHEN** the summary response includes `p1d`, `p3d`, and `p7d` trend objects
- **THEN** each delta is displayed with its sign and the `cm` unit and colored by direction without recomputing the trend locally

#### Scenario: Some trends omitted
- **WHEN** the summary response omits one or more trend fields
- **THEN** the omitted deltas are shown as unavailable while present deltas render normally

### Requirement: History graph supports 24 h, 3 d, and 10 d windows
The dashboard SHALL use the summary's observation history to render the trend graph for 24 h, 3 d, and 10 d periods, mapping observation timestamps to epoch milliseconds and preserving chronological order, slicing, and downsampling behavior.

#### Scenario: Ten-day history is rendered
- **WHEN** a station has 10 days of 15-minute observations and the user selects the 10 d period
- **THEN** the graph displays a downsampled chronological series covering the most recent observations with endpoints preserved

#### Scenario: Period switch recomputes graph
- **WHEN** the user selects a different graph period
- **THEN** the graph is recomputed from the already loaded observation history without requiring another network request

#### Scenario: Insufficient history
- **WHEN** the station has fewer than two observation points
- **THEN** the graph area remains empty without crashing or showing stale points from a previous station

### Requirement: Dashboard falls back to cache when offline
The app SHALL write successful dashboard payloads to a versioned cache, including nullable values and measurement time, and SHALL show cached data marked as offline when a refresh fails and no fresh data can be loaded.

#### Scenario: Refresh fails with valid cached dashboard
- **WHEN** the user refreshes and the network request fails while a new-format cached dashboard exists
- **THEN** the app displays the cached data with the offline indicator and does not clear the screen

#### Scenario: Cached dashboard contains missing values
- **WHEN** a cached dashboard has no latest value, missing trends, or missing location coordinates
- **THEN** offline loading succeeds and shows the unavailable placeholders instead of failing or showing zero

#### Scenario: Refresh succeeds after offline display
- **WHEN** a later refresh succeeds
- **THEN** fresh data replaces cached data, the offline indicator clears, and the cache is updated

#### Scenario: Legacy cached dashboard is ignored
- **WHEN** only a legacy Spin-format cached dashboard exists for the station
- **THEN** the app treats it as unavailable rather than displaying incompatible data

### Requirement: Cover and dashboard share migrated values

The active cover SHALL display the latest level, datum qualifier, and 24 h trend from the same migrated dashboard state and indicate offline cache usage consistently with the dashboard, including on map-root launches with a saved station.

#### Scenario: Cover shows current reading
- **WHEN** the dashboard has a latest value and 24 h trend
- **THEN** the cover shows the rounded level with its `cm` unit and datum qualifier matching the dashboard, the signed 24 h delta, and the offline label only when data came from cache

#### Scenario: Saved station launch still updates cover
- **WHEN** the app launches with a saved station on the map root landing page
- **THEN** cached/live data loading for that saved station still updates the cover level and 24 h trend without opening the dashboard over the map

#### Scenario: Selection cleared after missing station
- **WHEN** the selected station is cleared as missing or unresolvable
- **THEN** the app shows the map landing page with a pick-station hint (closing any open dashboard), does not show demo/sample data, and the cover shows the non-station placeholder rather than stale readings

### Requirement: Dashboard shows compact hero and vertical gauge staff

The station dashboard SHALL show the current level in a compact split hero with stacked 24 h/3 d/7 d deltas and a vertical Sailfish-styled gauge staff for available gauge-height characteristics plus the current level. Gauge-height eligibility SHALL be case-insensitive and unit-compatible, excluding depth values (`TuGLW`, `TuRNW`) and unknown shortnames from shared scales; missing markers/staff are omitted rather than invented.

#### Scenario: Full gauge staff is rendered
- **WHEN** a station provides gauge-height characteristics such as NNW/NW, MNW, GlW, MW, MHW, M_I/M_II, HSW, HW, and HHW plus a current level
- **THEN** the vertical staff spans those values with a labeled current-level marker and labeled reference markers

#### Scenario: Fairway-depth values are excluded from gauge height
- **WHEN** the station includes `TuGLW`, `TuRNW`, or another non-gauge-height depth/unknown characteristic
- **THEN** those values are not plotted on the gauge-height staff but remain visible in reference values/legend

#### Scenario: Incompatible units are excluded from shared scales
- **WHEN** a characteristic unit differs from the summary's `water_level.unit`
- **THEN** it is not plotted on the shared gauge staff/chart and remains shown in the reference list with its own unit

#### Scenario: Hero MW comparison requires matching unit
- **WHEN** the current level and the `MW` characteristic are both finite but their units differ
- **THEN** the hero does not calculate or display a numeric difference versus MW

#### Scenario: Partial or missing characteristics
- **WHEN** a station provides a subset of gauge-height characteristics or none at all
- **THEN** the staff plots/hides only available markers without fabricated ticks, and hides cleanly when no gauge-height values exist

#### Scenario: Current level outside reference range
- **WHEN** the finite current level is below the lowest or above the highest available reference value, including zero or negative gauge readings
- **THEN** the staff range extends to include the current marker and its label remains visible without treating zero/negative as missing

#### Scenario: Single, equal, or coincident marker values
- **WHEN** only one reference exists, all references share a value, or current/reference values coincide so min equals max
- **THEN** the staff applies deterministic padded range handling without division by zero, keeps coincident markers/labels readable, and prioritizes the current-level label before secondary labels

#### Scenario: Dense marker labels remain readable
- **WHEN** several characteristic values are close together on the staff
- **THEN** secondary labels are deterministically nudged, skipped, or merged visually with non-color marker-style differences while every value remains listed in reference values and the current label is never obscured

### Requirement: Dashboard groups reference values with metadata

The dashboard SHALL group available characteristics into averages (MNW/MW/MHW with timespan), shipping and flood marks (GlW/TuGLW/M_I/HSW/M_II and other shipping/depth marks), and historical extremes (NNW/NW/HW/HHW with occurrences), preserving each API entry's own value, unit, and metadata without lossy merging. Empty groups and empty metadata lines SHALL be omitted; unknown shortnames appear in a generic group.

#### Scenario: Complete reference groups are shown
- **WHEN** the station summary contains full characteristic values
- **THEN** all applicable groups show each entry's value/unit and present timespan, valid-from, and occurrence metadata

#### Scenario: Distinct values or metadata are never merged lossily
- **WHEN** characteristics such as HSW/M_II or NNW/NW have different values, dates, or metadata
- **THEN** each entry keeps its own value and metadata (values may not be collapsed into a shared row that hides differences)

#### Scenario: Partial groups are omitted cleanly
- **WHEN** a station is missing all characteristics of one group
- **THEN** that empty group is not shown while available groups render normally

#### Scenario: Empty reference section is hidden
- **WHEN** a station has no characteristic values at all
- **THEN** the reference-values heading and all reference groups are omitted while the graph and legend remain usable

#### Scenario: Unknown shortname or empty longname falls back
- **WHEN** the API returns an unknown shortname or an empty/missing longname
- **THEN** it appears in a generic reference group using the API longname when present, or the shortname alone when longname is empty, without inventing a description
- **AND** only recognized depth names (`TuGLW`/`TuRNW`) receive depth wording/grouping; unknown `Tu*`/`M_*` names use the generic group and fallback text

#### Scenario: Multiple occurrences format cleanly
- **WHEN** an entry provides multiple occurrence dates
- **THEN** the dates are displayed in localized comma-separated order without dropping any date

### Requirement: Trend graph overlays contextual reference thresholds

The period-selectable trend graph SHALL retain its observation slicing/downsampling and empty-history behavior while overlaying labeled, unit-compatible gauge-height thresholds chosen by a deterministic bounded contextual window around the observed series; far historical extremes SHALL not flatten the series, and absent/depth/mismatched-unit thresholds produce no line.

#### Scenario: Contextual thresholds overlay the graph
- **WHEN** a station has observations and unit-compatible gauge-height thresholds near the observed series (for example MNW/MW/GlW for Mannheim)
- **THEN** those threshold lines and compact labels are drawn over the graph while the observation curve stays readable

#### Scenario: Far historical extremes do not flatten the graph
- **WHEN** HHW/HW/NNW are far outside the observed series range
- **THEN** the contextual chart window keeps a readable range and omits far extremes from the graph while retaining them on the gauge staff/reference list

#### Scenario: Flat, short, or missing history
- **WHEN** observations are flat or very short-span, empty, or fewer than two points
- **THEN** the contextual window enforces a minimum floor span without division by zero where a graph renders, and fewer than two points still shows the empty graph per existing behavior

#### Scenario: Depth or unit-mismatched thresholds are not charted
- **WHEN** `TuGLW`/`TuRNW` or a threshold with unit different from the summary unit would otherwise fall in the chart window
- **THEN** no chart line is drawn for it

#### Scenario: Nearby threshold captions avoid overlap
- **WHEN** multiple charted thresholds are close enough that their captions would overlap
- **THEN** all threshold lines remain drawn while captions are deterministically nudged or omitted as needed without overlapping each other

#### Scenario: Period switching preserves thresholds
- **WHEN** the user switches between 24 h, 3 d, and 10 d periods
- **THEN** the graph recomputes from existing history with the same deterministic threshold/window rules

#### Scenario: No thresholds or hidden staff layout
- **WHEN** no gauge-height thresholds exist or the gauge staff is hidden
- **THEN** the graph renders as before without threshold lines and can use the full content width

### Requirement: Dashboard displays server navigation states

The dashboard SHALL display server-provided `navigation_state.state_mnw_mhw` and `state_nsw_hsw` as localized labels (Low, Normal, High, Unknown) with non-color symbols/prefixes, neutral styling for Unknown, and never derive states locally. Cached/offline states SHALL be labeled as from the last update rather than live, because the server evaluates freshness at fetch time.

#### Scenario: Normal navigation states are shown
- **WHEN** the server returns `state_mnw_mhw: "normal"` and `state_nsw_hsw: "normal"`
- **THEN** the dashboard displays Normal for the MNW–MHW range and Normal for the NSW–HSW shipping range without color-only cues

#### Scenario: Low or high server states are shown
- **WHEN** the server returns low or high states for a station
- **THEN** the corresponding localized Low/High label with a directional/status symbol or prefix is displayed

#### Scenario: Missing or unknown navigation state
- **WHEN** navigation state data is missing or unrecognized
- **THEN** the dashboard displays Unknown with neutral styling without blocking the graph, gauge, or reference values

#### Scenario: Cached navigation states are historical, not live
- **WHEN** a dashboard loaded from cache/offline was fetched while the server considered the station fresh
- **THEN** its navigation states remain the server values but are labeled as from the last update/offline rather than implying current freshness; the app does not locally change them to Unknown

### Requirement: Dashboard has an inline expandable legend controlled by an info button

The dashboard SHALL provide a visible accessible info/legend button colocated with one inline native Sailfish `ExpandingSection` titled **Legend & abbreviations**, sharing one page-level expanded state and a flat non-scrolling `Column` body. Expanded content SHALL define every displayed acronym and navigation state, fall back to API longname/shortname for unknown entries, remain available with no characteristics, work offline, and be localized.

#### Scenario: Info button toggles the inline legend
- **WHEN** the user taps the info/legend button on the station dashboard
- **THEN** the inline legend section expands in view and tapping again collapses it; the page remains the only scroll container

#### Scenario: Legend explains all displayed abbreviations
- **WHEN** the legend is expanded for a station showing MNW, MW, MHW, HSW, HHW, HW, NNW, NW, GlW, TuGLW, TuRNW, M_I, and M_II
- **THEN** every displayed acronym has a plain-language explanation with unit/date-context notes and fairway-depth distinctions, using case-insensitive matching

#### Scenario: Navigation states and cached semantics are explained
- **WHEN** the legend is expanded
- **THEN** it explains that MNW–MHW compares latest fresh content with MNW/MHW and NSW–HSW with HSW, that the server reports Unknown for missing/stale data at evaluation time, and that cached states show the last server evaluation

#### Scenario: Unknown or empty-longname acronym uses safe fallback
- **WHEN** the station includes an unrecognized shortname or an entry with empty longname
- **THEN** the legend lists the shortname with the API longname when present or shortname alone without inventing text
- **AND** fairway-depth wording is only applied to recognized `TuGLW`/`TuRNW` entries

#### Scenario: Legend remains available without characteristics
- **WHEN** a station has zero characteristic values and navigation states are Unknown or missing
- **THEN** the info button/legend still expands to explain navigation states and Unknown behavior

#### Scenario: Legend works offline and is localized
- **WHEN** the dashboard is displayed from cached summary data or in German locale
- **THEN** the legend expands with cached characteristic context and translated German labels/definitions without requiring network access

### Requirement: Station context resets correctly across identity and accessibility rules

The dashboard SHALL clear characteristic values and navigation states to empty/unknown on station identity change, missing selection, legacy-pending resolution, or API base/client swap, while preserving displayed context during same-station refresh (including failed-refresh fallback). All affected properties SHALL emit NOTIFY updates, gauge/chart data shall have text equivalents, controls meet touch sizing, and no extra network requests are made.

#### Scenario: Switching stations clears stale gauge context
- **WHEN** the user selects a different station or clears the missing/legacy selection
- **THEN** the previous gauge staff, reference groups, and navigation states are cleared to empty/unknown before new data loads

#### Scenario: Same-station refresh keeps context until replacement
- **WHEN** the user refreshes the same station and the request is loading or fails with cached data
- **THEN** the previously displayed gauge context/references/states remain visible and are replaced only by the new successful summary

#### Scenario: API base/client swap clears server-scoped context
- **WHEN** a connection test succeeds for a different normalized API base
- **THEN** any in-flight station request from the old server is invalidated, loading is cleared, previous server-scoped dashboard/map state and gauge context are reset, and a fresh fetch starts with the new client
- **AND** a late response from the old server cannot repopulate or persist station data

#### Scenario: Same-base connection test preserves context
- **WHEN** a connection test succeeds for the same normalized API base as the current client
- **THEN** the displayed gauge/reference/navigation context is not cleared, and an in-flight same-base fetch remains valid

#### Scenario: Cached dashboard restores gauge context offline
- **WHEN** the app is offline with a cached summary containing characteristic values and navigation states
- **THEN** the dashboard renders cached gauge context, reference groups, historical-labeled navigation states, and legend with the existing offline notice

#### Scenario: Default navigation state and NOTIFY ordering
- **WHEN** the dashboard has not yet loaded a station summary or new threshold/chart data arrives
- **THEN** navigation states read as Unknown (never undefined) and all bound gauge/chart/legend properties refresh on their NOTIFY signals

#### Scenario: Accessibility and German strings
- **WHEN** the dashboard is used with accessibility/screen-reader or in German locale
- **THEN** gauge/chart information is also available as text in reference values/legend, new German translations are present, and touch controls are reachable

### Requirement: Dashboard navigates to upstream and downstream main-flow stations

The station dashboard SHALL show visible upstream and downstream navigation buttons driven by the current summary's main-flow same-water neighbor IDs, SHALL move to an available neighbor in place through the existing station-selection flow without adding a new page-stack entry, and SHALL disable a direction when the current station's summary has no valid neighbor for it.

#### Scenario: Middle station navigates both directions
- **WHEN** the current station summary provides valid upstream and downstream same-water neighbor IDs
- **THEN** both navigation buttons are enabled, and tapping upstream or downstream selects that neighbor and updates the dashboard to show that station

#### Scenario: River endpoints or self-links disable missing direction
- **WHEN** the current station summary has no upstream neighbor, no downstream neighbor, or a self-link (case-insensitive)
- **THEN** the missing/self-linked direction's button is disabled while a valid other direction remains usable

#### Scenario: Older servers or cached summaries disable navigation
- **WHEN** the summary comes from an older server or old cached payload without main-flow navigation fields
- **THEN** the dashboard still renders and both navigation buttons are disabled until a summary with navigation links loads

#### Scenario: Navigation stays on the same page
- **WHEN** the user moves to a neighboring station from a dashboard opened from the map
- **THEN** the new station replaces the displayed station in place with no extra page pushed, and Back returns to the preserved map viewport and preview

#### Scenario: Neighbor move reuses selection persistence and recents
- **WHEN** the user moves to a neighboring station
- **THEN** the neighbor becomes the saved last station and the first recent entry with duplicate removal and the three-entry cap, favorite/quick-access state and cover update for that station, and existing offline cache-first then refresh loading applies

#### Scenario: Navigation clears previous station state while loading
- **WHEN** a neighbor station is selected and its summary is loading
- **THEN** previous station readings, graph, gauge context, and navigation links are cleared to unavailable/empty, navigation buttons are disabled while loading and legacy-pending, and the controller rejects calls for loading/legacy-pending states or targets that are no longer current links

#### Scenario: Cached neighbor links become actionable after refresh settles
- **WHEN** a cached neighbor summary loads first and its background refresh then succeeds, fails, or times out
- **THEN** the cached links become actionable when loading clears, and remain usable after an offline failed/timed-out refresh while the cached summary stays displayed; a superseded completion cannot change the selected station or links

#### Scenario: Offline cached neighbor remains navigable
- **WHEN** the device is offline and the selected neighbor has a cached base-scoped summary
- **THEN** the cached neighbor dashboard, labels, and navigation links load without network access; a neighbor without cached data shows the existing error/unavailable state without stale previous-station values

#### Scenario: Cache-only neighbor keeps saved and recent metadata after restart
- **WHEN** a neighbor with unknown catalog metadata is first opened offline using only its cached summary and the app restarts
- **THEN** the saved last station and matching recent entry have name/river filled from the base-scoped cache without overwriting known metadata, and a later successful refresh reconciles canonical fetched metadata

#### Scenario: Neighbor ID comparison uses canonical spelling
- **WHEN** the neighbor ID or loaded metadata differs in letter case from the current station ID or catalog/map ID
- **THEN** self-link and recent-station checks compare case-insensitively, recents do not duplicate the station, and the next summary request uses the catalog/map canonical ID spelling when available

#### Scenario: Neighbor missing on server returns to map from any origin
- **WHEN** a summary request for the neighbor returns a genuine station-not-found error while the dashboard is open from the map or Favorites, or becomes active after another page was on top
- **THEN** the app clears the invalid selection, removes saved station settings, returns to the existing map landing page (popping non-map pages above it), and shows the pick-station prompt without demo data

#### Scenario: Different-base swap resets links; same-base test preserves them
- **WHEN** a connection test succeeds for a different normalized API base
- **THEN** displayed navigation links reset until a fresh summary for the new server loads; when the normalized API base is unchanged, the current station and links remain and an in-flight same-base fetch stays valid

#### Scenario: Cross-water branches are not traversed
- **WHEN** a station summary includes cross-water primary neighbor IDs or extra `connections` entries
- **THEN** dashboard navigation uses only the main-flow same-water neighbor IDs and does not follow cross-water branch connections

#### Scenario: Navigation controls are localized and accessible
- **WHEN** the dashboard is displayed in German locale or with accessibility enabled
- **THEN** upstream/downstream are icon-only arrow buttons with distinct left/right icons, translated German accessible names/tooltips, non-color directional distinction, and touch-target-friendly native Sailfish sizing, and a legacy-pending or loading state disables them safely

### Requirement: Dashboard offers River view for the current station's water

The station dashboard SHALL show only the station name in its header (no river suffix) and SHALL offer a centered navigation-row action labeled with the selected station's non-empty river name that opens River view without changing selection, recents, or dashboard context. The action SHALL stay hidden/disabled for unknown water or pending legacy migration and preserve existing controls/accessibility.

#### Scenario: Open River view from dashboard
- **WHEN** the user activates the centered `RHEIN` river button on the dashboard of a station with water `RHEIN`
- **THEN** River view opens for `RHEIN`, the selected station and its dashboard state stay unchanged, and Back returns to the dashboard

#### Scenario: Dashboard header favors long station names
- **WHEN** a station with a long name such as `ZIEGELHAUSEN AMS` is shown
- **THEN** the header shows the station name without the ` / RIVER` suffix, and the river action still exposes the river name and accessible River view label

#### Scenario: Dashboard river action unavailable without water
- **WHEN** the station has no usable water or legacy selection migration is pending
- **THEN** the River view action is disabled or hidden and starts no river request

#### Scenario: Existing dashboard controls remain usable
- **WHEN** the River view action is added to the dashboard header/actions in portrait/German
- **THEN** upstream/downstream arrows, favorite star, pull-down menu, and touch targets remain usable and accessible with real German translations
