# Spec Delta

## MODIFIED Requirements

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
