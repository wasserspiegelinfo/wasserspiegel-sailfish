# Design

## Context

Issue #45: from the map view, users should pull down the menu and choose **Search water** to find a river by name and open River view without locating a station marker on the map. River view (`RiverPage.qml`) already opens for any `requestedWater` and calls `AppController::openRiverView` (`GET /api/v1/waters/{water}/overview?period=P10D`). `MapPage.qml` has a `PullDownMenu` currently containing Search stations, Favorites, Nearest to map center, Refresh map, Settings, Logs, About. `StationPickerPage.qml` shows the existing native search pattern (fixed `SearchField` header above a `SilicaListView`; `searchStations` uses the Rust `filter_stations` helper).

The API has no public list-of-waters endpoint. However `GET /api/v1/stations` returns the complete paginated catalog (base-scoped cached in `v2/stations.json`), and every station summary contains `water`. The app already loads this catalog on map open (`ensureStationListLoaded`, cache-first then stale background refresh) and uses it for station search. River overview resolution is Unicode-case-insensitive and prefers exact spelling, so preserving the catalog's exact `water` strings is sufficient.

## Goals / Non-Goals

**Goals:**
- Avoid a long initial list: before at least two characters, show a few suggested waters (favorite-station waters first, then random catalog waters to fill); after two characters filter live by river/water name, then open River view in one tap.
- Reuse the existing cached station catalog lifecycle/offline behavior and Rust pure-helper testing conventions; no backend or new endpoint.
- Native Sailfish Silica search page, accessible/localized strings, clean Back stack (map → search water → river view/dashboard).

**Non-Goals:**
- New API endpoint, fuzzy/semantic ranking, water search history/recents/favorites, station search changes, map geometry/zoom changes, selecting stations directly from search, landscape.

## Decisions

### Water index and filter (Rust + controller)

Add a pure Rust helper in `wasserspiegel-core` (exposed via cxx / used by controller) that derives distinct non-empty trimmed `water` strings from the cached station catalog and filters them:
- the controller treats queries shorter than 2 trimmed characters as suggestion state with no filter matching (no network request): distinct waters of favorite stations (matched to catalog spelling) first, capped at a fixed total of 5 suggestions: take distinct favorite-station waters first (up to 5), then fill remaining slots with random distinct catalog waters excluding already listed waters, so cold start with no favorites still shows options;
- for a query of at least 2 trimmed characters, match by substring on Unicode full case fold (`unicode-casefold`, already used for water overview echo validation), so `strasse` matches `Straße` and case variants match; trim query; return sorted alphabetically;
- deduplicate exact trimmed water strings; ignore empty/whitespace names; no artificial low result cap (list virtualization handles the catalog's distinct waters).
Expose FFI helper and add deterministic Rust tests for sorted filtered matches, dedupe/trim/empty skipping, favorite-water priority + random fill without duplicates/cold start, casefold/diacritic-like matches, substring matches, no matches, and exact spelling preservation; add a deterministic fixture check in `rust/smoke/bridge_smoke.cpp` (and live catalog smoke if useful).

`AppController` exposes `Q_PROPERTY(QVariantList waterSearchResults ... NOTIFY waterSearchResultsChanged)` plus `Q_INVOKABLE void onWaterSearchOpened()` and `Q_INVOKABLE void searchWaters(const QString &query)`. `onWaterSearchOpened` triggers the existing `ensureStationListLoaded()` (cache-first; stale background refresh) and computes favorite-first/random-fill suggested waters for empty/short queries; queries shorter than 2 trimmed characters show suggestions without network requests, re-rolling random filler per page open while keeping favorite waters first/deduped and capping the list at 5 total. `searchWaters` filters the currently loaded `m_stationList` for queries of at least 2 trimmed characters (and requests catalog load if empty). Store the last query and recompute/emit when the catalog list settles (`stationListReady`; also failed catalog fetch retains cached list if any). Reuse existing `stationsLoading`/`stationsLoadingChanged` and catalog error/retry semantics; no new network calls while typing. If the catalog is unavailable and offline, existing error/stations loading state is shown; cached catalog works fully offline. Selecting a water only pushes `RiverPage`—it does not call `selectStation`, does not touch recents/favorites/cover, and does not fetch the water overview until RiverPage opens.

### Water search page

Add `qml/pages/WaterSearchPage.qml` styled like `StationPickerPage.qml`: fixed header with `PageHeader { title: qsTr("Search water") }` and `SearchField` (placeholder `qsTr("Water name, e.g. Rhein")`, live `onTextChanged: appController.searchWaters(text)`), above a `SilicaListView` of result rows (`BackgroundItem`/list row showing exact water name, accessible name/role, touch sizing). Use `onWaterSearchOpened()` in `Component.onCompleted`; call `searchWaters(page.searchText)` on `stationListReady`/page activation to reflect updated catalog. Queries shorter than 2 trimmed characters show a `Suggested waters` section with favorite-station waters first followed by random catalog fillers (also when cold start has no favorites); queries of at least 2 characters show alphabetical matches with a compact loading indicator while catalog is loading with no cached results; show explicit empty/no-match text (`No matching waters` for non-empty query, or catalog error/retry guidance when no catalog data is available); include PullDownMenu **Reload water list** calling the existing catalog reload/ensure force path and keep the search field tappable above the list overlay (lesson from StationPicker). Selecting a row pushes `RiverPage.qml` with `{ requestedWater: waterName, returnToDashboard: false }`. Search page state (`searchText`/results) stays in the page while covered by RiverPage/Dashboard so Back returns to the same filtered list; Back from search returns to the map with viewport/preview preserved.

### Map entry and stack behavior

Add `MenuItem { text: qsTr("Search water"); onClicked: pageStack.push(Qt.resolvedUrl("WaterSearchPage.qml")) }` to `MapPage.qml`'s PullDownMenu next to Search stations, without changing selection or map state. Stack: Map → Search water → River view → Dashboard; row selection from RiverPage uses existing map-origin behavior (`returnToDashboard: false` pushes Dashboard), and Back walks Dashboard → River view → Search water (query preserved) → Map. No station summary requests occur until a River view row is opened. River view's active-page resume guard and per-page `requestedWater` restore remain unchanged.

### Localization, docs, and release metadata

Add real German translations for Search water menu/page title, search placeholder, loading/no-match/no-catalog/reload strings and accessibility names; verify zero `unfinished` German entries and clean committed build/lupdate leaves catalogs unchanged. Update README map pull-down/water search behavior (catalog-derived names, alphabetical/live filtering, offline cache, navigation/Back stack, no selection change), About changelog/version `0.11.0`, RPM `Version: 0.11`/changelog. No new Sailjail permissions/dependencies.

## Risks / Trade-offs

- **Catalog unavailable/empty offline** -> reuse base-scoped catalog cache; show loading/error/retry and empty state; do not fabricate waters.
- **Unicode/diacritic river names** -> use `unicode-casefold` substring matching tests (e.g. `strasse` ↔ `Straße`) and preserve exact catalog spelling for the River view request; duplicate exact trimmed names deduped.
- **Large water list / long names** -> alphabetical list virtualization via SilicaListView; truncate visually with fade/accessible full name; no low cap; German layout check.
- **Back-stack/state drift** -> search page owns query/results; River view owns requestedWater; map preserves viewport/preview; no selection/recents mutation from water search.
- **No API list endpoint** -> catalog-derived water names are exactly what River endpoint resolves; unknown/empty catalog cases handled visibly; no backend change.
- **Rollback** -> additive QML page/menu item + controller property/invokable + Rust helper; removing feature leaves map/station search/River view unchanged.
