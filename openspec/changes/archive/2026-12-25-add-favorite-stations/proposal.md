# Proposal

## Why

Users want to reach frequently checked stations from the map without zooming or searching every time. The map landing page already provides quick access to the saved last and recent stations, but favorite/star toggles were deferred from the map work (issue #7); adding locally persisted favorites with visible star toggles, map quick-access integration, and a dedicated list page makes recurring station checks one tap away and keeps working offline.

## What Changes

- Add visible favorite star buttons on the existing station surfaces: the dashboard header (for the selected station), the map preview card (for the previewed station), and station rows in the picker (search, nearby, and recent rows). One tap toggles favorite state; state uses filled/outline plus an accessible name, and toggling a picker row does not select or close the picker.
- Persist favorite stations locally in QSettings as ordered records containing station ID, name, and river metadata (no coordinates, no backend account/sync), newest favorite first, deduplicated, explicitly synced, and validated on load so malformed stored entries are ignored safely.
- Apply the existing legacy PegelOnline UUID to slug migration to favorite IDs through a pure Rust helper: resolve via catalog `external_ids` case-insensitively, prefer the `pegelonline` mapping, deduplicate resolved favorites case-insensitively preserving order, hide unresolved legacy entries while the catalog is unavailable without rewriting storage, drop unresolved legacy IDs only once a complete non-empty network catalog is available, and never send a legacy UUID to a summary request. Non-legacy slug favorites absent from the catalog are kept, not deleted.
- Add a new Favorites page (`FavoritesPage`) reached from the map PullDownMenu **Favorites** entry: it lists every favorite in stored order, shows name/river and unavailable state, lets the user open the station dashboard on primary tap when available, remove any favorite in place (including unavailable ones), and locate a favorite on the map when it has finite coordinates (returning to the map and centering/highlighting/previewing it). It has an explicit empty state and works offline from cached/bundled metadata.
- Keep missing/unavailable favorites instead of auto-deleting them: only after a successful complete non-empty **network** station catalog fetch omits a stored slug favorite ID, mark it unavailable and show it disabled with a remove/unfavorite action on the map strip and Favorites page; stored metadata remains and the favorite can be removed. Empty/incomplete network catalog responses are ignored for availability and destructive migration, and while offline, before any catalog load, after a failed fetch, or when only cached catalog data is available, favorites remain usable from stored/cached/bundled metadata. If a later successful network fetch contains the station, it becomes available again.
- Update the map quick-access strip to include favorites alongside last and recent stations in a single deduplicated strip capped at three: saved last and recents come first in existing order, then favorites fill any remaining slots (most recently favorited first); suggested stations appear only when there are no favorites, saved station, or recents. An unavailable favorite chip is disabled for opening the dashboard and offers a clear remove action; Locate remains limited to stations with finite map coordinates.
- Update the Sailfish build metadata (`wasserspiegel.pro`), German translations and source template, README/About changelog/copy as needed, and verify offline/host tests plus real-device flows (toggles, persistence across restart, migration, removal, unavailable state, quick-access ordering/deduplication, favorites page navigation/locate, German strings, accessibility/touch targets).
- **Out of scope**: backend accounts, server-side sync, or shared favorites; changing dashboard readings/graph content beyond the star toggle; a favorites section in the picker; GPS/location permission work; map tiles/QtLocation.

## Capabilities

### New Capabilities

- `favorite-stations`: Local favorite management across dashboard, map preview card, picker rows, and a dedicated Favorites list page: star toggles, offline metadata-backed persistence, legacy UUID migration, unavailable-favorite handling, and removal.

### Modified Capabilities

- `map-landing-page`: The quick-access strip now includes favorites after last/recents within the three-station cap, deduplicates across all three sources, shows suggestions only when there is no history or favorites, and presents unavailable favorites as disabled/removable chips; quick-access primary-tap behavior is updated to exempt unavailable favorite chips.

## Impact

- **Code**: `rust/src/migration.rs` and `rust/src/lib.rs` (favorite migration helper/FFI/tests, bridge smoke); `src/appcontroller.{h,cpp}` (favorite persistence/state, toggle/remove/migration/availability, quick-access rebuilds, NOTIFY groups); `qml/pages/{DashboardPage,MapPage,StationPickerPage,FavoritesPage}.qml`, `qml/components/MapView.qml` as needed; `wasserspiegel.pro`; `translations/harbour-wasserspiegel{-de,}.ts`; `README.md`, `qml/pages/AboutPage.qml`, `rpm/wasserspiegel.spec` if version/changelog is updated.
- **Data**: New QSettings key for favorite station records (`id`, `name`, `water`) in the existing sandbox-safe `settings.ini`; no backend/API changes and no new network requests.
- **Users**: One-tap favoriting/unfavoriting on dashboard, map preview, picker rows, and favorites page; capped map quick-access integration with last/recents precedence; unavailable favorites remain visible as disabled/removable rather than silently disappearing; works offline and survives restarts.
