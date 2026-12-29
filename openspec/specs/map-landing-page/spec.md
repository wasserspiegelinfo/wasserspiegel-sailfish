# map-landing-page Specification

## Purpose
Defines the map-first landing experience: an offline Germany/river vector map with station markers and trend colors, a selected-station preview card, quick access to recent stations, map-center nearest lookup, and explicit loading, offline, freshness, timeout, and error states.

## Requirements

### Requirement: Map is the root landing screen and preserves state across detail navigation

The app SHALL open the map landing page as its initial page on fresh installs and subsequent launches, showing a Germany overview without auto-zoom; the dashboard SHALL be pushed only for a selected station, saved-station data SHALL still refresh for the cover, and the map's viewport and preview selection SHALL survive a dashboard visit and Back.

#### Scenario: Fresh install opens map
- **WHEN** the app launches with no saved station or recents
- **THEN** the map landing page is shown at the Germany overview and a pick/search-station hint is visible without demo readings or a demo dashboard

#### Scenario: Subsequent launch opens map with saved station
- **WHEN** the app launches with a saved last station and recents
- **THEN** the map landing page is shown at the Germany overview without auto-zoom, the saved last/recent stations are available in the quick-access strip and as cached map markers, and the saved station's cached/live data still refreshes so the cover shows its reading

#### Scenario: Missing or cleared selection shows map prompt
- **WHEN** a saved station is cleared because it is missing or unresolvable
- **THEN** the app remains on the map landing page with a pick-station prompt and the cover shows its no-station placeholder instead of opening a demo-data dashboard

#### Scenario: Station missing while dashboard is on top
- **WHEN** a summary request for the open dashboard returns a genuine station-not-found error
- **THEN** the app clears the invalid selection, closes the dashboard back to the map landing page with a pick-station prompt, removes the saved station settings, and leaves the cover on its no-station placeholder without demo readings

#### Scenario: Back from dashboard restores map state
- **WHEN** the user opens a station dashboard from the map and then navigates back
- **THEN** the same map page instance, viewport, and selected preview station are restored without reloading or resetting the map view

### Requirement: Map provides station search through the existing picker

The map SHALL offer a search action in its pull-down menu that opens the existing station picker for local search and recent-station selection, and selecting a station from that picker SHALL commit the selection and open the station dashboard; returning from the picker without selecting SHALL leave the map viewport and preview unchanged.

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

The map SHALL derive marker colors and legend states from the API `trend_status` (`rising`, `falling`, `stable`, `unknown`) without recomputing trends locally, SHALL pair every state with a non-color cue, SHALL use a color-blind-safe palette, and SHALL render stale, no-data, non-collectable, inactive, or unrecognized statuses as neutral `unknown`; the legend SHALL explain the API's ±5 cm/24 h stable band.

#### Scenario: Trend statuses map to marker states and legend
- **WHEN** overview stations report `rising`, `falling`, `stable`, or `unknown` trend statuses
- **THEN** markers use the corresponding color and non-color cue, and the legend describes all four states including the ±5 cm/24 h stable band

#### Scenario: Stale or missing data is neutral
- **WHEN** a station has `latest: null`, `is_stale: true`, `is_collectable: false`, or an `unknown` trend status
- **THEN** its marker and card use the neutral unknown/no-data state and never display a rising or falling state

#### Scenario: Unrecognized or missing status normalizes to unknown
- **WHEN** the overview returns an absent or unrecognized `trend_status` value
- **THEN** the station still parses and renders with the neutral `unknown` marker state rather than failing the map load

#### Scenario: Legend is readable without relying on color alone
- **WHEN** the legend is viewed in either Sailfish theme or by a color-blind user
- **THEN** each state is distinguishable by icon/arrow and text label as well as color, with readable contrast

#### Scenario: No shippability claim is shown
- **WHEN** the map legend and station card are displayed
- **THEN** no "shippable"/"not shippable" status or navigation claim is shown because no authoritative source exists

### Requirement: Overview station data is shown as provided by the API

The app SHALL render overview fields from `GET /api/v1/map/overview?period=P90D` without recomputing statuses, SHALL show unavailable placeholders for missing latest/trend/stats/status values instead of zero or false states, SHALL qualify cm with the datum only when a recognized non-gauge datum is present, and SHALL keep measurement, data-generated, and fetch/cache times distinct.

#### Scenario: Station with full overview data renders
- **WHEN** the overview contains a station with latest value, 24 h/3 d/7 d trends, stats, and statuses
- **THEN** the card displays the latest level/unit, 24 h delta, trend/level/range status labels, measurement timestamp, and 90-day range context from the response

#### Scenario: Station with missing or partial values
- **WHEN** the overview station has null latest, an empty or partial trend object, null stats, or an absent status
- **THEN** the affected card fields and statuses show unavailable/neutral placeholders rather than `0 cm`, `stable`, or `normal`

#### Scenario: Normalnull datum is identified
- **WHEN** an overview station reports `datum: "normalnull"`
- **THEN** the card labels its centimeter value as relative to Normalnull rather than presenting it identically to a gauge datum

#### Scenario: Absent or null datum key is accepted
- **WHEN** the deployed overview response omits the `datum` key or returns `datum: null`
- **THEN** the payload parses successfully and the card shows the standard centimeter label without a Normalnull qualifier

#### Scenario: Measurement, data-generated, and fetch times stay distinct
- **WHEN** a station has a measurement timestamp, the response has `generated_at`, and the app has a local fetch/cache timestamp
- **THEN** the card's measurement label uses the station's latest observation timestamp, the map freshness timestamp uses `generated_at`, and cache/offline behavior uses the fetch/cache state without conflating the three

### Requirement: Tapping a marker previews the station without committing selection

Tapping a map marker or selecting it through the nearest/GPS action SHALL preview it in the station card without changing saved last/recent stations; the card SHALL show name, river, latest level/unit/datum where known, 24 h delta, trend/level/range statuses, measurement time, stale/no-data state, and distance with a lookup-source label; marker-only previews that disappear after refresh SHALL close/disable, while a GPS nearby preview with fallback metadata SHALL remain as a neutral card.

#### Scenario: Marker tap shows preview card
- **WHEN** the user taps a station marker
- **THEN** the card appears for that station with its current overview values and the saved last station and recents remain unchanged

#### Scenario: Preview does not pollute recents
- **WHEN** the user taps several markers in sequence without opening details
- **THEN** none of those preview taps are added to the saved recent-station list or replace the saved last station

#### Scenario: Preview shows distance after nearest
- **WHEN** the preview station was chosen by the map-center nearest or GPS nearby action
- **THEN** the card shows the distance in kilometers labelled relative to the lookup source (map center or your location respectively)

#### Scenario: Preview disappears after refresh
- **WHEN** the overview refresh or fallback switch no longer contains a marker-only previewed station
- **THEN** the preview card closes or is disabled and does not show stale values for a station absent from the map data

#### Scenario: GPS nearby preview survives refresh
- **WHEN** an overview refresh or fallback switch temporarily drops a station that was previewed from a nearby GPS result carrying fallback metadata
- **THEN** the card remains as a neutral unavailable-data preview with its coordinates/name/river, and can still be committed

### Requirement: Open details commits the selection and opens the dashboard

The station card's "Open details" action SHALL commit the previewed station through the existing selection flow (persist station id/name/water, update recents with dedupe and cap of three) and push the existing dashboard page; tapping an available quick-access station chip SHALL open that station's dashboard directly with the same commit behavior, while an unavailable favorite chip SHALL not open the dashboard and SHALL offer removal instead.

#### Scenario: Open details from preview
- **WHEN** the user activates "Open details" on a previewed station
- **THEN** that station becomes the saved last station and first recent entry, and the existing dashboard page opens for it

#### Scenario: Quick-access chip opens dashboard directly
- **WHEN** the user taps the primary action of an available recent-station or favorite-station chip
- **THEN** that station is committed and its dashboard opens directly without map pan or zoom

#### Scenario: Unavailable favorite chip does not open dashboard
- **WHEN** the user taps the primary area of an unavailable favorite-station chip
- **THEN** the dashboard does not open, the saved last station and recents remain unchanged, and the chip's remove action remains available

### Requirement: Quick-access strip shows recent and last stations

The map SHALL show a persistent quick-access strip of saved last, recent, and favorite stations in that order (deduplicated, cap three), with favorites filling remaining slots; with no history or favorites it SHALL show two distinct suggested stations from bundled/cached metadata without persisting them. It SHALL show unavailable favorites as disabled/removable chips, omit the strip only when no metadata exists, provide Locate only for mapped finite coordinates, and work offline.

#### Scenario: Strip lists deduplicated recents
- **WHEN** recents contain the saved last station and other recent stations
- **THEN** each station appears once in the strip, ordered most recent first, with no duplicate of the last station

#### Scenario: Saved last station appears with empty recents
- **WHEN** a saved last station exists but the recent-station list is empty or does not contain it
- **THEN** the saved last station is included in the quick-access strip without duplicating it later

#### Scenario: Favorites fill remaining quick-access slots
- **WHEN** the saved last station and recents occupy fewer than three slots and favorites exist
- **THEN** favorites appear after those entries in most-recently-favorited-first order until the strip reaches three stations, with a favorite also present in last/recents appearing once in its earlier position

#### Scenario: Favorites are capped on the strip
- **WHEN** the saved last station and recents already occupy all three strip slots and favorites also exist
- **THEN** the strip shows only the last/recents entries while the Favorites page still lists every favorite

#### Scenario: Empty history suggests two stations
- **WHEN** there are no saved, recent, or favorite stations and station metadata is available
- **THEN** the quick-access strip shows two distinct suggested stations from bundled/cached locations without adding them to persisted recents or favorites, and tapping one commits it normally

#### Scenario: Favorites suppress suggested stations
- **WHEN** favorites exist but there is no saved last station or recent station
- **THEN** the quick-access strip shows favorites (up to the cap) and does not show suggested stations

#### Scenario: Empty strip is hidden
- **WHEN** no favorite, recent, saved, or suggested station metadata is available
- **THEN** no empty quick-access strip is shown

#### Scenario: Favorite chip opens dashboard directly
- **WHEN** the user taps the primary action of an available favorite-station chip on the strip
- **THEN** that station is committed and its dashboard opens directly without map pan or zoom

#### Scenario: Unavailable favorite chip is disabled and removable
- **WHEN** a favorite chip is shown for a favorite marked unavailable
- **THEN** tapping its primary area does not open the dashboard, the chip shows its unavailable state, and its remove/unfavorite action removes it from favorites; its locate action is hidden or disabled

#### Scenario: Secondary locate centers the station
- **WHEN** the user activates the locate action on a quick-access chip whose station is on the map
- **THEN** the map centers on that station, highlights it, and opens its preview card

#### Scenario: Locate is disabled for unmapped stations
- **WHEN** a quick-access station has missing coordinates or is absent from the map data
- **THEN** its locate action is hidden or disabled while its primary tap still commits and opens the dashboard for an available station

#### Scenario: Quick access works offline
- **WHEN** the network is unavailable but cached station metadata or stored favorite metadata exists
- **THEN** the quick-access strip still lists the cached/stored stations and remains actionable, with remove available for unavailable favorites and locate limited to mapped stations

### Requirement: Map-center nearest finds the closest geolocated station

A map-center action SHALL find the single closest station with finite coordinates to the current map center using great-circle distance among shown map stations, SHALL center/highlight it, show its distance in km in the preview card, SHALL show an actionable message when none exists, and SHALL itself not start device location acquisition.

#### Scenario: Nearest station is found
- **WHEN** the user triggers the map-center nearest action with stations having valid coordinates available
- **THEN** the closest station to the map center is centered, highlighted, previewed in the card, and shown with its distance in kilometers

#### Scenario: Nearest works with catalog fallback
- **WHEN** only neutral catalog-fallback stations are displayed on the map
- **THEN** the nearest action still finds the closest geolocated station and previews its basic station information with unavailable data placeholders

#### Scenario: Nearest includes stations without current data
- **WHEN** the closest geolocated station has no current latest value or is non-collectable
- **THEN** it is still returned as the closest station and previewed as a neutral no-data card

#### Scenario: No geolocated stations available
- **WHEN** the map-center action runs and no station has finite coordinates
- **THEN** the app shows an actionable no-geolocated-stations message and leaves manual search/map selection available

#### Scenario: No location permission or GPS request
- **WHEN** the user triggers the map-center nearest action
- **THEN** it uses only the current map center and displayed station data, does not start device location acquisition, and performs no background positioning (device location is only used by the separate explicit GPS action)

### Requirement: Map loading, offline cache, freshness, and error states are explicit

The map SHALL show loading when no cache exists, display cached overview immediately, refresh when the map/app becomes active if the cache is older than one hour (treating negative age as stale) and on manual pull-down, show data-generated time separately from cached/offline notice, keep cached or catalog-fallback data on failure/timeout, and never cache invalid responses.

#### Scenario: First load without cache
- **WHEN** the map opens with no cached overview and the fetch is in progress
- **THEN** a loading indicator is shown and no false empty-success state is displayed

#### Scenario: Cached overview shown immediately
- **WHEN** the map opens with a cached overview younger than one hour
- **THEN** cached markers and quick access are displayed immediately with the data-generated time and no refresh is started until activation/age rules or manual refresh require it

#### Scenario: Stale cache refreshes on activation
- **WHEN** the map page becomes active or the app resumes and the cached overview is older than one hour or its age is negative from clock skew
- **THEN** one background refresh starts without clearing cached markers

#### Scenario: Offline or timeout uses cached overview
- **WHEN** an overview refresh fails with a timeout, network, or server error while a cached overview exists
- **THEN** the loading state stops, cached stations remain on the map with an explicit cached/offline notice and retry action, and no partial or empty overview replaces them

#### Scenario: Overview request times out
- **WHEN** the overview request exceeds the client's bounded connect or global timeout
- **THEN** the fetch fails with a network/timeout error, loading clears, cached overview or catalog fallback remains usable with retry, and the app never hangs or writes partial cache data

#### Scenario: Overview unavailable falls back to catalog markers
- **WHEN** no usable overview exists and the overview endpoint fails, times out, or returns route-not-found on an older server
- **THEN** the app shows an error/retry or "map overview unavailable / needs API ≥ v0.2.0" notice and still renders cached station-catalog markers with neutral/unknown status, keeping quick access and manual search available

#### Scenario: Cached indicator only when stale or failed
- **WHEN** a fresh cache was loaded and the last refresh succeeded (or no refresh was needed this session)
- **THEN** the map shows the data-generated time without an offline/cached warning; the cached/offline notice appears only when the last refresh failed or the cache is stale with no successful refresh this session

#### Scenario: Invalid overview response is not cached
- **WHEN** the overview response cannot be parsed or is missing required response fields
- **THEN** the app reports a parse error, keeps any previous complete cached overview, and does not write the invalid payload to cache

#### Scenario: Overview route-not-found does not loop global config state
- **WHEN** the overview endpoint returns 404 route-not-found on a valid API base that lacks the map endpoint
- **THEN** the map shows the scoped unavailable-overview notice and catalog fallback without toggling the global configuration/Settings banner loop

#### Scenario: Configuration error banner
- **WHEN** the configured API URL is invalid or empty at startup/save
- **THEN** the map shows a visible configuration notice that opens Settings, and the app does not crash or send requests to an invalid URL; ordinary network unreachability is reported as a map/network error rather than a configuration error

### Requirement: Map rendering and hit testing remain responsive with the full catalog

The map SHALL cull markers outside the visible viewport, draw static geography without per-frame full-scene repaint, and bound redraw/hit-testing work so panning and zooming with the full station catalog meet a <=16 ms marker-repaint target (warn above 33 ms) on the target device; marker taps SHALL resolve to one deterministic station within a touch-sized hit area even where markers overlap.

#### Scenario: Full catalog performance
- **WHEN** the map displays the full active station catalog (~788 markers) and the user pans or zooms
- **THEN** offscreen markers are not drawn, static geometry is not repainted every frame, and the marker layer stays within the repaint budget without visible multi-frame stalls on the target phone

#### Scenario: Overlapping markers resolve deterministically
- **WHEN** the user taps near overlapping markers
- **THEN** exactly one station is previewed using a deterministic nearest-within-hit-area rule, tie-broken by station id

### Requirement: Map UI follows Sailfish Silica patterns and platform localization

The map page SHALL use native Sailfish Silica controls, theme colors/padding, safe margins, and page semantics without fake system chrome, glass/blur effects, or unverified map APIs; pull-down actions SHALL remain reachable without stealing map pan/pinch gestures, interactive targets SHALL meet touch-target sizing, and all new user-facing strings SHALL have German translations.

#### Scenario: Native Sailfish presentation
- **WHEN** the map page is inspected on the Sailfish target
- **THEN** it uses native page/header/menu/card/button patterns and theme styling, with no fake status bar, blur/glass surface, or unverified QtLocation dependency

#### Scenario: Map gestures and menu actions do not conflict
- **WHEN** the user drags/pinches the map or pulls down from the page chrome
- **THEN** map gestures pan/zoom without accidentally opening the pull-down menu, and pull-down actions remain reachable from the page chrome

#### Scenario: Touch targets and localization
- **WHEN** the map controls, quick-access chips, and card actions are displayed in German locale
- **THEN** buttons and locate actions meet the platform touch-target size and display translated German strings rather than untranslated placeholders

### Requirement: Map provides a bottom-left GPS locate action

The map SHALL show a bottom-left GPS locate button opposite the info/legend button; tapping it SHALL run the explicit one-shot GPS lookup with a visible Cancel state, center/zoom on a valid in-bounds fix with a distinct user marker and accuracy when available, keep nearby results usable with a notice when a fix is outside map bounds, and leave the Germany overview unchanged until tapped.

#### Scenario: GPS button is positioned opposite info button
- **WHEN** the map page displays
- **THEN** the GPS IconButton appears bottom-left opposite the bottom-right info/legend button and no location acquisition starts automatically

#### Scenario: Locating state with cancel
- **WHEN** the user taps the GPS button
- **THEN** a locating/refining state with a visible Cancel action is shown while manual map/search remain usable

#### Scenario: Fix centers map on user with marker and nearby list
- **WHEN** a valid in-bounds fix (fresh or recent hint) is applied
- **THEN** the map centers/zooms on the user's location, draws a distinct user marker (+ accuracy label/circle where available), and shows the top-3 nearby list

#### Scenario: Fix outside map bounds stays useful
- **WHEN** a valid fix lies outside the map's Germany bounds
- **THEN** the map does not center/draw an off-map user marker, shows a notice, and still shows the ranked nearby-stations list and manual options

#### Scenario: GPS errors stay actionable on the map
- **WHEN** positioning permission is denied/revoked, Positioning is disabled/unavailable/ambiguous, the app deadline expires without a hint, or station metadata is empty
- **THEN** the map shows combined actionable in-app guidance with Retry and never blocks manual map/search or crashes

### Requirement: Map nearby-stations list previews and commits stations

The map SHALL show the top-3 nearby station rows with name/river and km distance labelled from your location; tapping a row SHALL center/highlight the station and open the preview card (using a neutral fallback preview/highlight if the station is absent from the current overview), Open details SHALL commit through the existing selection flow, closing the card SHALL restore the list if results remain, and GPS distance labels SHALL stay distinct from map-center distance labels.

#### Scenario: Nearby row previews on map
- **WHEN** the user taps a station row in the map nearby list
- **THEN** the map centers/highlights that station and opens the preview card labelled relative to your location; Open details commits it through the existing selection/recents flow

#### Scenario: Catalog-only nearby station previews neutrally
- **WHEN** a nearby result is absent from the current map overview (for example inactive or bundled-only)
- **THEN** the map still highlights/previews it with a neutral unavailable-data card and can commit it, and an overview refresh while previewing it does not break the card

#### Scenario: Nearby list and preview card cooperate
- **WHEN** the preview card is open while nearby results exist
- **THEN** the card remains usable and closing it returns to the nearby results without losing the last fix in memory

#### Scenario: Nearby list can be dismissed
- **WHEN** the user closes the nearby-stations list while a fix is shown
- **THEN** the list panel closes while the user marker/last fix remain in memory, and a new GPS request or Retry shows the list again

#### Scenario: Map-center distance remains distinct
- **WHEN** the preview came from the map-center nearest action instead of GPS
- **THEN** the distance label stays relative to the map center, not your location

### Requirement: Map station preview offers River view without committing selection

The map station preview card SHALL show only the station name in its title and label its River view action with the previewed station's non-empty river name. Activating it SHALL open River view for that water without committing selection or changing map viewport/preview, with the action unavailable/hidden when water is unknown and accessible/localized.

#### Scenario: River view from a map preview
- **WHEN** the user previews a station (for example `BESIGHEIM WEHR UP` on `NECKAR`) and activates the river-name button (`NECKAR`)
- **THEN** the card title shows only the station name, River view opens for `NECKAR`, saved/recent stations are unchanged, and Back returns to the map with the same viewport and preview station

#### Scenario: Preview without river name omits/disables River view
- **WHEN** a previewed station has no usable water name
- **THEN** the River view action is disabled or absent and no river request is started from it

#### Scenario: Map legend/menu and touch targets remain intact
- **WHEN** the preview card is shown in portrait/German or with assistive controls
- **THEN** the new action has an accessible name, meets touch-target sizing, has a real German translation, and does not break the existing preview card actions or map gestures

### Requirement: Map pull-down menu offers Search water

The map pull-down menu SHALL include a **Search water** item that opens water search without changing the selected station, recents, favorite/cover state, or map viewport/preview, so Back returns to the preserved map.

#### Scenario: Open Search water from the map menu
- **WHEN** the user pulls down the map menu and taps Search water
- **THEN** the water search page opens with its favorite/cold-start suggested waters or catalog loading, the map's selected station/recents/preview are unchanged, and Back returns to the same map state

#### Scenario: Search water menu item is accessible/localized
- **WHEN** the map menu is shown in German or with assistive controls
- **THEN** the Search water item has a real German translation, is reachable from the native pull-down menu, and does not interrupt map pan/pinch or other menu actions
