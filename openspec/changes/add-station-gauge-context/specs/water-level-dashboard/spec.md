# Spec Delta

## ADDED Requirements

### Requirement: Dashboard shows a compact hero and vertical gauge staff

The station dashboard SHALL present the current level with a compact stacked trend summary and a vertical Sailfish-styled gauge staff spanning available gauge-height reference values plus the current level. The staff SHALL plot only gauge-height characteristics (excluding `TuGLW`), include labeled current/threshold markers with collision handling, and omit missing markers or the staff rather than inventing values.

#### Scenario: Full gauge staff is rendered
- **WHEN** a station provides gauge-height characteristics such as NNW/NW, MNW, GlW, MW, MHW, M_I/M_II, HSW, HW, and HHW plus a current level
- **THEN** the vertical staff spans those values with the current level marker and labeled reference markers

#### Scenario: TuGLW is excluded from gauge height
- **WHEN** the station includes `TuGLW` (fairway depth below GlW) alongside gauge-height characteristics
- **THEN** TuGLW is not plotted on the gauge-height staff and remains visible in the reference values/legend with its depth distinction

#### Scenario: Partial or missing characteristics
- **WHEN** a station provides only a subset of characteristics or none at all
- **THEN** the staff plots/hides only what is available without fabricated ticks, and a dashboard with no gauge-height characteristics hides the staff cleanly

#### Scenario: Current level outside characteristic range
- **WHEN** the current level is below the lowest or above the highest available reference value
- **THEN** the staff range extends to include the current marker and its label remains visible

#### Scenario: Dense marker labels remain readable
- **WHEN** several characteristic values are close together on the staff
- **THEN** labels are nudged, skipped/combined visually, or otherwise kept non-overlapping while the reference-values section still lists every value

### Requirement: Dashboard groups reference values with metadata

The dashboard SHALL show available characteristic values in grouped sections—averages (MNW/MW/MHW with timespan), shipping and flood marks (GlW/TuGLW/M_I/HSW/M_II), and historical extremes (NNW/NW/HW/HHW with occurrences)—with shortname, plain-language label or API longname, value/unit, and present metadata. Empty groups SHALL be omitted, and unknown shortnames SHALL appear in a generic group using their API longname.

#### Scenario: Complete reference groups are shown
- **WHEN** the station summary contains complete characteristic values for Mannheim-style data
- **THEN** all three reference groups display their values with timespan, valid-from, and occurrence metadata where provided

#### Scenario: Partial groups are omitted cleanly
- **WHEN** a station is missing all characteristics of one group
- **THEN** that empty group is not shown while available groups render normally

#### Scenario: Unknown characteristic shortname falls back
- **WHEN** the API returns a characteristic shortname not in the dashboard's known grouping
- **THEN** it appears in a generic reference group with its API longname, value, and unit rather than being dropped

### Requirement: Trend graph overlays relevant reference thresholds

The existing period-selectable trend graph SHALL keep its observation slicing and downsampling behavior and SHALL overlay labeled characteristic thresholds relevant to the visible level range without flattening the data series. Historical extremes outside the contextual chart range remain available on the gauge staff and reference list; absent thresholds produce no lines.

#### Scenario: Contextual thresholds overlay the graph
- **WHEN** a station has observations and relevant reference thresholds near the observed range (for example MNW/MW/GlW for Mannheim)
- **THEN** those threshold lines and labels are drawn over the graph while the observation curve remains readable

#### Scenario: Far historical extremes do not flatten the graph
- **WHEN** HHW/HW/NNW are far outside the observed series range
- **THEN** the graph keeps a readable value range for the series rather than stretching to all historical extremes

#### Scenario: Period switching preserves thresholds
- **WHEN** the user switches between 24 h, 3 d, and 10 d periods
- **THEN** the graph recomputes from existing history while retaining applicable threshold overlays

#### Scenario: No thresholds available
- **WHEN** the station has no characteristic values
- **THEN** the graph renders as before with no threshold lines and no error

### Requirement: Dashboard displays server navigation states

The dashboard SHALL display the server-provided `navigation_state.state_mnw_mhw` and `state_nsw_hsw` values as localized labels (Low, Normal, High, Unknown) alongside the relevant reference context, SHALL render missing/unrecognized states as Unknown with neutral styling, and SHALL never derive these states locally.

#### Scenario: Normal navigation states are shown
- **WHEN** the server returns `state_mnw_mhw: "normal"` and `state_nsw_hsw: "normal"`
- **THEN** the dashboard displays Normal for the MNW–MHW range and Normal for the NSW–HSW shipping range

#### Scenario: Low or high server states are shown
- **WHEN** the server returns low or high states for a station
- **THEN** the corresponding localized Low/High label and distinct non-color cue are displayed

#### Scenario: Missing or unknown navigation state
- **WHEN** navigation state data is missing or unrecognized
- **THEN** the dashboard displays Unknown with neutral styling without blocking the graph, gauge, or reference values

### Requirement: Dashboard has an inline expandable legend controlled by an info button

The dashboard SHALL provide a visible, touch-sized info/legend button that toggles one inline Sailfish `ExpandingSection` titled **Legend & abbreviations**. Expanded content SHALL explain every acronym shown on the dashboard in plain language with units/metadata notes, explain the MNW–MHW and NSW–HSW navigation states, note that TuGLW is fairway depth below GlW and not a gauge height, fall back to the API longname for unknown shortnames, work offline, and be localized in German.

#### Scenario: Info button toggles the inline legend
- **WHEN** the user taps the info/legend button on the station dashboard
- **THEN** the inline legend section expands in place, and tapping again collapses it

#### Scenario: Legend explains all displayed abbreviations
- **WHEN** the legend is expanded for a station showing MNW, MW, MHW, HSW, HHW, HW, NNW, NW, GlW, TuGLW, M_I, and M_II
- **THEN** every displayed acronym has a plain-language explanation with unit/date-context notes and the TuGLW fairway-depth distinction

#### Scenario: Navigation states are explained in the legend
- **WHEN** the legend is expanded
- **THEN** it explains that MNW–MHW states compare the latest fresh level with MNW/MHW and NSW–HSW states compare it with HSW, and that unavailable/stale data yields Unknown

#### Scenario: Unknown acronym uses API longname
- **WHEN** the station includes an unrecognized characteristic shortname
- **THEN** the legend lists that shortname with the API-provided longname and unit

#### Scenario: Legend works offline and is localized
- **WHEN** the dashboard is displayed from cached summary data or in German locale
- **THEN** the legend expands with cached characteristic context and displays translated German labels/definitions without requiring network access

### Requirement: Station context clears on switch and respects accessibility

The dashboard SHALL clear characteristic values and navigation state to empty/unknown whenever the selected station changes or loading starts, SHALL repopulate them from the new summary, and SHALL emit NOTIFY updates for every affected QML property. Gauge/chart drawing SHALL have equivalent text in the reference values and legend, controls SHALL meet Sailfish touch sizing, and no new dashboard data SHALL require extra network requests beyond the existing summary fetch.

#### Scenario: Switching stations clears stale gauge context
- **WHEN** the user switches from one station to another
- **THEN** the previous gauge staff, reference groups, and navigation states are cleared or shown unavailable until the new summary loads

#### Scenario: Cached dashboard restores gauge context offline
- **WHEN** the app is offline with a cached summary containing characteristic values and navigation states
- **THEN** the dashboard renders cached gauge context, reference groups, navigation states, and legend while showing the existing offline notice

#### Scenario: Accessibility and German strings
- **WHEN** the dashboard is used with accessibility/screen-reader or in German locale
- **THEN** gauge/chart information is also available as text, new German translations are present, and touch controls are reachable
