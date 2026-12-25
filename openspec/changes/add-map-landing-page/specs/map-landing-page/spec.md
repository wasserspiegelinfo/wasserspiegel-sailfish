# Spec Delta

## Purpose

Defines the map-first landing experience: an offline Germany/river vector map with station markers and trend colors, a selected-station preview card, quick access to recent stations, map-center nearest lookup, and explicit loading, offline, and error states.

## ADDED Requirements

### Requirement: Map is the root landing screen and preserves state across detail navigation

The app SHALL open the map landing page as its initial page on fresh installs and subsequent launches, showing a Germany overview without auto-zoom; the station dashboard SHALL be pushed only for a selected station, and the map's viewport and preview selection SHALL survive a dashboard visit and Back.

#### Scenario: Fresh install opens map
- **WHEN** the app launches with no saved station or recents
- **THEN** the map landing page is shown at the Germany overview and a pick/search-station hint is visible without demo readings or a demo dashboard

#### Scenario: Subsequent launch opens map with saved station
- **WHEN** the app launches with a saved last station and recents
- **THEN** the map landing page is shown at the Germany overview without auto-zoom, and the saved last/recent stations are available in the quick-access strip and as cached map markers

#### Scenario: Missing or cleared selection shows map prompt
- **WHEN** a saved station is cleared because it is missing or unresolvable
- **THEN** the app remains on the map landing page with a pick-station prompt and the cover shows its no-station placeholder instead of opening a demo-data dashboard

#### Scenario: Back from dashboard restores map state
- **WHEN** the user opens a station dashboard from the map and then navigates back
- **THEN** the same map page instance, viewport, and selected preview station are restored without reloading or resetting the map view

### Requirement: Map provides station search through the existing picker

The map SHALL offer a visible action that opens the existing station picker for local search and recent-station selection, and selecting a station from that picker SHALL commit the selection and open the station dashboard; returning from the picker without selecting SHALL leave the map viewport and preview unchanged.

#### Scenario: Search opens picker and selection opens dashboard
- **WHEN** the user opens search from the map, picks a station, and then navigates back
- **THEN** the station is committed as the saved last station and first recent, its dashboard is shown, and Back returns to the preserved map

#### Scenario: Cancelling search preserves map
- **WHEN** the user leaves the picker without selecting a station
- **THEN** the map viewport and preview remain as they were before opening search

### Requirement: Map renders bundled offline Germany and river geography with station markers

The map SHALL render a bundled simplified Germany outline and major river lines offline from local vector data with attribution notes, SHALL draw markers for stations whose coordinates are finite and within the map area, SHALL omit stations with missing or non-finite coordinates from the map without removing them from search, and SHALL support pan and zoom without online map tiles or network tile requests.

#### Scenario: Online or offline map render
- **WHEN** the map screen is displayed with or without network access
- **THEN** the Germany outline and simplified river lines render from bundled data with no tile requests, and the attribution/license note is reachable

#### Scenario: Stations with coordinates appear on map
- **WHEN** the overview catalog contains stations with finite latitude and longitude
- **THEN** each such station has a marker placed at its geographic position on the map

#### Scenario: Stations without coordinates remain searchable
- **WHEN** a station has missing or non-finite latitude/longitude
- **THEN** no marker is drawn for it, and it still appears in picker search and can be selected through the picker

#### Scenario: Pan and zoom remain bounded
- **WHEN** the user drags or pinch-zooms the map
- **THEN** the viewport moves or scales within configured bounds around Germany and does not expose an unbounded blank area

### Requirement: Map markers and legend reflect API trend status with accessible cues

The map SHALL derive marker colors and legend states from the API `trend_status` values (`rising`, `falling`, `stable`, `unknown`) without recomputing trends locally, SHALL pair every state with a non-color cue (directional icon/arrow or explicit label), SHALL use a color-blind-safe palette, and SHALL render stale, no-data, non-collectable, and inactive stations as neutral/unknown rather than as a false trend.

#### Scenario: Trend statuses map to marker states and legend
- **WHEN** overview stations report `rising`, `falling`, `stable`, or `unknown` trend statuses
- **THEN** markers use the corresponding color and non-color cue, and the legend describes all four states

#### Scenario: Stale or missing data is neutral
- **WHEN** a station has `latest: null`, `is_stale: true`, `is_collectable: false`, or an `unknown` trend status
- **THEN** its marker and card use the neutral unknown/no-data state and never display a rising or falling state

#### Scenario: Legend is readable without relying on color alone
- **WHEN** the legend is viewed in either Sailfish theme or by a color-blind user
- **THEN** each state is distinguishable by icon/arrow and text label as well as color, with readable contrast

#### Scenario: No shippability claim is shown
- **WHEN** the map legend and station card are displayed
- **THEN** no "shippable"/"not shippable" status or navigation claim is shown because no authoritative source exists

### Requirement: Overview station data is shown as provided by the API

The app SHALL map overview fields from `GET /api/v1/map/overview?period=P90D` as returned, SHALL display `level_status` as reference-level state and `range_status` as 90-day range state without recomputing either locally, SHALL display unavailable placeholders for missing latest, trend, stats, or status values instead of zero or a false normal state, and SHALL qualify centimeter values with the station datum when it is not the default gauge datum.

#### Scenario: Station with full overview data renders
- **WHEN** the overview contains a station with latest value, 24 h/3 d/7 d trends, stats, and statuses
- **THEN** the card displays the latest level/unit, 24 h delta, trend/level/range status labels, measurement timestamp, and 90-day range context from the response

#### Scenario: Station with missing values
- **WHEN** the overview station has null latest, empty trend, or null stats
- **THEN** the affected card fields and statuses show unavailable/neutral placeholders rather than `0 cm`, `stable`, or `normal`

#### Scenario: Normalnull datum is identified
- **WHEN** an overview station reports `datum: "normalnull"`
- **THEN** the card labels its centimeter value as relative to Normalnull rather than presenting it identically to a gauge datum

### Requirement: Tapping a marker previews the station without committing selection

Tapping a map marker or selecting it through the nearest action SHALL show it as a preview in the station card without changing the saved last station or recent-station list; the card SHALL show name, river, latest level/unit/datum where known, 24 h delta, trend/level/range statuses, measurement time, stale/no-data state, and distance when produced by the nearest action.

#### Scenario: Marker tap shows preview card
- **WHEN** the user taps a station marker
- **THEN** the card appears for that station with its current overview values and the saved last station and recents remain unchanged

#### Scenario: Preview does not pollute recents
- **WHEN** the user taps several markers in sequence without opening details
- **THEN** none of those preview taps are added to the saved recent-station list or replace the saved last station

#### Scenario: Preview shows distance after nearest
- **WHEN** the preview station was chosen by the nearest action
- **THEN** the card shows the distance in kilometers from the map center used for the lookup

### Requirement: Open details commits the selection and opens the dashboard

The station card's "Open details" action SHALL commit the previewed station through the existing selection flow (persist station id/name/water, update recents with dedupe and cap of three) and push the existing dashboard page; tapping a quick-access station chip SHALL open that station's dashboard directly with the same commit behavior.

#### Scenario: Open details from preview
- **WHEN** the user activates "Open details" on a previewed station
- **THEN** that station becomes the saved last station and first recent entry, and the existing dashboard page opens for it

#### Scenario: Quick-access chip opens dashboard directly
- **WHEN** the user taps the primary action of a recent-station chip
- **THEN** that station is committed and its dashboard opens directly without map pan or zoom

### Requirement: Quick-access strip shows recent and last stations

The map SHALL show a persistent quick-access strip of cached recent/last stations (deduplicated, preserving the existing cap of three), SHALL hide the strip when there are no eligible stations, SHALL provide a secondary locate action that centers/highlights the station on the map and opens its preview card, and SHALL keep the strip usable from cached metadata while offline.

#### Scenario: Strip lists deduplicated recents
- **WHEN** recents contain the saved last station and other recent stations
- **THEN** each station appears once in the strip, ordered most recent first, with no duplicate of the last station

#### Scenario: Empty strip is hidden
- **WHEN** there are no recent or saved stations, or legacy entries are still unresolved
- **THEN** no empty quick-access strip is shown

#### Scenario: Secondary locate centers the station
- **WHEN** the user activates the locate action on a quick-access chip
- **THEN** the map centers on that station, highlights it, and opens its preview card

#### Scenario: Quick access works offline
- **WHEN** the network is unavailable but cached station metadata exists
- **THEN** the quick-access strip still lists the cached stations and remains actionable

### Requirement: Map-center nearest finds the closest geolocated station

A map action SHALL find the single closest station with finite coordinates to the current map center using great-circle distance, SHALL center and highlight that station, show it in the preview card, and display its distance in kilometers; it SHALL show an actionable message when no geolocated station exists and SHALL not request GPS or location permission.

#### Scenario: Nearest station is found
- **WHEN** the user triggers the nearest action with stations having valid coordinates available
- **THEN** the closest station to the map center is centered, highlighted, previewed in the card, and shown with its distance in kilometers

#### Scenario: No geolocated stations available
- **WHEN** the nearest action runs and no station has finite coordinates
- **THEN** the app shows an actionable no-geolocated-stations message and leaves manual search/map selection available

#### Scenario: No location permission or GPS request
- **WHEN** the map or nearest action is used
- **THEN** the app does not request device location, does not add a Location permission, and performs no background positioning

### Requirement: Map loading, offline cache, freshness, and error states are explicit

The map SHALL show a loading state when no cached overview exists, SHALL display cached overview immediately when available, SHALL refresh the overview on map open when the cache is older than one hour and on manual pull-down refresh, SHALL show an explicit stale/cached freshness indicator, and SHALL preserve cached markers and quick access when offline; failed or invalid overview loads SHALL never replace a complete cached overview.

#### Scenario: First load without cache
- **WHEN** the map opens with no cached overview and the fetch is in progress
- **THEN** a loading indicator is shown and no false empty-success state is displayed

#### Scenario: Cached overview shown immediately
- **WHEN** the map opens with a cached overview
- **THEN** cached markers and quick access are displayed immediately while freshness is shown and a refresh runs only when the cache is older than one hour or the user requests it

#### Scenario: Offline uses cached overview
- **WHEN** the overview refresh fails with network or server error while a cached overview exists
- **THEN** the cached stations remain on the map with an explicit cached/freshness notice and no partial or empty overview replaces them

#### Scenario: Overview unavailable falls back to catalog markers
- **WHEN** no usable overview exists and the overview endpoint fails or is unavailable
- **THEN** the app shows an error/retry notice and still renders cached station-catalog markers with neutral/unknown status, keeping quick access and manual search available

#### Scenario: Invalid overview response is not cached
- **WHEN** the overview response cannot be parsed or is missing required response fields
- **THEN** the app reports a parse error, keeps any previous complete cached overview, and does not write the invalid payload to cache

#### Scenario: Configuration error banner
- **WHEN** the configured API URL is invalid or unreachable
- **THEN** the map shows a visible configuration notice that opens Settings, and the app does not crash or send requests to an invalid URL

### Requirement: Map rendering and hit testing remain responsive with the full catalog

The map SHALL cull markers outside the visible viewport and bound redraw/hit-testing work so panning and zooming remain responsive with the full station catalog on the target device; marker taps SHALL resolve to one deterministic station within a touch-sized hit area even where markers overlap.

#### Scenario: Full catalog performance
- **WHEN** the map displays the full active station catalog (hundreds of markers) and the user pans or zooms
- **THEN** offscreen markers are not drawn and the interaction remains responsive on the target phone

#### Scenario: Overlapping markers resolve deterministically
- **WHEN** the user taps near overlapping markers
- **THEN** exactly one station is previewed using a deterministic nearest-within-hit-area rule

### Requirement: Map UI follows Sailfish Silica patterns and platform localization

The map page SHALL use native Sailfish Silica controls, theme colors/padding, safe margins, and standard page/pull-down patterns without fake system chrome, glass/blur effects, or unverified map APIs; interactive targets SHALL meet Sailfish touch-target sizing, and all new user-facing strings SHALL have German translations.

#### Scenario: Native Sailfish presentation
- **WHEN** the map page is inspected on the Sailfish target
- **THEN** it uses native page/header/menu/card/button patterns and theme styling, with no fake status bar, blur/glass surface, or unverified QtLocation dependency

#### Scenario: Touch targets and localization
- **WHEN** the map controls, quick-access chips, and card actions are displayed in German locale
- **THEN** buttons and locate actions meet the platform touch-target size and display translated German strings rather than untranslated placeholders
