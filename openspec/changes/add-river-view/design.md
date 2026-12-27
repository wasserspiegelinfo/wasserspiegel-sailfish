# Design

## Context

Issue #29 ("River view") asks users to see one specific river and all stations on it, with compact current status, without the distraction of the full map `MapPage`. The sibling API has merged and deployed `GET /api/v1/waters/{water}/overview?period=P10D` (wasserspiegel-api PR #35). It returns `{water, generated_at, period, unit, stations}` where `stations` are active stations for the resolved canonical water, in origin-to-mouth order using stored orientation, and each station reuses the map-overview compact shape (`id`, `name`, `water`, `location.km/latitude/longitude`, `is_active`, `is_collectable`, `datum`, `is_stale`, `latest`, numeric `trend`, `stats`, `trend_status`, `level_status`, `range_status`). The app currently has `MapPage` (map overview with station preview, quick access, GPS/nearest, pull-down menu), `DashboardPage` (selected station detail with upstream/downstream/favorite/actions), and `FavoritesPage`/`StationPickerPage`; no river page or navigation to one.

The app is Rust (`wasserspiegel-core`) + thin C++ `AppController` + Sailfish Silica QML. Existing map overview is fetched in a worker, cached base-scoped in v2 cache (`map_overview.json`) with a one-hour freshness threshold (`MAP_OVERVIEW_CACHE_MAX_AGE_MS`), rendered as variant maps in QML, and uses map-station status semantics we can reuse. The app remains portrait-only; no new permissions or API changes are needed.

## Goals / Non-Goals

**Goals:**
- View one river's active stations ordered origin to mouth, with current level/unit/datum, km, 24 h trend, and API trend/level/range statuses using symbols/text + color, without a full map.
- Open River view from the map station preview and station dashboard, preserving origin state and Back behavior; open any station row into the existing dashboard/selection flow.
- Fetch/cache per-water overview with safe URL encoding, correct 404/unknown-water distinction, base/water-scoped cache, stale-response safety, offline preservation, and actionable loading/empty/error states.
- Reuse existing Rust/domain/cache/controller/QML conventions and ship with Sailfish Silica accessibility/localization and release metadata.

**Non-Goals:**
- Backend/API changes, custom river search/picker, configurable period UI, branch/tributary routing, client-side orientation/reordering.
- Filtering/coloring the main map by river, or any geographic map embed inside River view.
- Background/periodic river polling (explicit open/activation freshness and pull-down Refresh only).
- Changing dashboard navigation/status semantics or landscape orientation.

## Decisions

### River page layout and presentation (chosen concept 1: vertical river spine)

Use native Sailfish Silica `Page`/`PageHeader`/`PullDownMenu`/vertical list (`qml/pages/RiverPage.qml`), following the chosen Gemini Neon concept 1 mockup at [mockups/river-view-concept-1.webp](mockups/river-view-concept-1.webp) (alternatives: [concept 2](mockups/river-view-concept-2.webp), [concept 3](mockups/river-view-concept-3.webp); preserving the same data/state/accessibility contract). The page shows the canonical river name, a compact context/freshness line (`<N> active stations · Updated <time> · 10d`, plus cached/offline/error context), an "Origin → Mouth" direction row with a trend-status tally (counts of rising/stable/falling/unknown derived directly from API `trend_status`, no local reclassification), and a `PullDownMenu` with Refresh (plus existing common actions as appropriate). Add a visible header-right refresh `IconButton` (`icon-m-refresh` or verified theme equivalent, accessible name/tooltip in English/German, disabled while loading) that forces the same single refresh request as pull-down Refresh, so users can force a fetch without discovering the pull-down gesture. No full map, fake chrome, or Material card grid.

The list is a vertical river rail/spine in API order: top origin ring, continuous left rail with inline `km` markers and status-shaped nodes (`▲` rising, `●` stable, `▼` falling, `◇` unknown/stale), and a bottom mouth arrow. Each full-width `BackgroundItem`-style row contains:
- the rail node and km label (`location.km` when finite; neutral placeholder otherwise), station name, and compact all-three API status line (`trend_status`, `level_status`, `range_status`, e.g. `▲ Rising · Near high · Normal`) using symbols/text as well as theme colors; missing latest/trends/statuses show neutral unavailable placeholders instead of zero/normal/stable;
- right-aligned current level (rounded, `unit`, with `above NN` only for recognized non-gauge datum) and signed 24 h delta, plus a row chevron/action affordance opening the station dashboard; stale/no-data and Normalnull qualifiers remain readable in both Sailfish themes and German.
- top origin / bottom mouth labels come from API order, never from assuming km always increases; rail rendering must stay continuous across variable-height rows, scrolling, and missing-km stations without synthetic map geometry.

The page shows a compact loading indicator while fetching; cached data remains visible with a cached/offline/freshness notice during/after a failed refresh; known waters with zero active stations show an explicit no-active-stations message; no-data `not_found` shows a river-not-found state; no-data other failures show an error/retry state. The page never sorts stations or recomputes statuses; it renders API order and values.

### Rust client, domain, cache, and error mapping

Add raw `WaterOverviewResponse` (or reuse the map overview station raw type plus `water`) and domain `WaterOverview` containing `water`, `generated_at_ms`, `fetched_at_ms`, `period`, `unit`, and `stations: Vec<MapStation>`; reuse the existing `MapStation::from_raw`/map-overview mapping so nullable/status/datum semantics stay identical. Validate non-empty canonical `water`, valid `generated_at`, non-empty `unit`/`period`, and station array; reject invalid payloads as parse errors. Do not sort or alter `stations`; the API already orders origin→mouth.

Build `GET {api_base}/api/v1/waters/{encoded_water}/overview?period=P10D` using a pure percent-encoding helper for the path segment: trim the requested water, reject empty, encode UTF-8 bytes as `%XX` except unreserved ASCII, encode `/`, `?`, `#`, `%`, spaces and non-ASCII so the water is one path segment. Public read headers remain empty (no auth); same connect/global timeout and error mapping as other endpoints. Extend `map_error` to classify HTTP 404 with a `water not found` envelope as the existing `CoreError::NotFound` (`not_found`) kind; preserve `route not found` as `Config` and `station not found` as `StationNotFound`. Add tests for URL encoding (spaces, non-ASCII, slash/punctuation), canonical echo/case-insensitive lookup, unknown-water 404 vs wrong-route 404, invalid period/400/429/5xx, sparse stations, empty stations, order preservation, and malformed payloads.

Cache per normalized API base and case-folded requested water (e.g. lowercased trimmed key) with a versioned envelope storing schema version, normalized base, canonical water, generated/fetched timestamps, period, unit, and stations. Use a collision-safe safe filename (stable hash of the folded water key plus envelope key verification) so arbitrary Unicode/spaces never become unsafe paths; a hash collision or mismatched base/water/key is a recoverable miss. Keep cache writes best-effort and do not overwrite complete cache on failed/invalid refresh. To prevent superseded worker results from writing stale cache, make the Rust fetch return the mapped overview without implicit cache write and expose an explicit `store_water_overview(requested_water, overview)` FFI commit called by `AppController` only after generation/current-water/client-base revalidation on the main thread (mirroring the cover-refresh cache-commit lesson); add deterministic reversed-order/base/water tests at the Rust seam.

### Controller state, freshness, and lifecycle

Add `AppController` River properties (e.g. `riverWater`, `riverStations`, `riverLoading`, `riverFromCache`, `riverFreshnessState`, `riverGeneratedAtMs`, `riverFetchedAtMs`, `riverError`, `riverErrorKind`, `riverHasData`) with NOTIFY signals, plus invokables for opening/loading a river (`openRiverView(water)`/equivalent) and forcing refresh from pull-down. Reuse `mapStationDataToVariantList()` or extract its shared conversion for `FfiMapStation` rows so km/latitude/longitude/latest/trend/stats/status fields stay consistent with map data.

Lifecycle:
- Opening a different water clears previous river rows/error/freshness before loading; same-water open may keep displayed data and refresh according to freshness.
- Dedicated `m_riverRequestGeneration` and `m_riverWater` snapshot: worker captures client holder, requested water, generation; completion applies only if generation, current water, and client holder still match. Ignore late responses after water change/base swap; never mutate UI/cache from stale completions. The fetch is a pure Rust call; the validated main-thread completion calls explicit cache store after revalidation.
- Load matching base/water cache synchronously first (marked cached), then fetch live when no cache or cache is stale (reuse the existing overview one-hour freshness policy/helper or a shared equivalent), and on pull-down Refresh always force a fetch. Do not start duplicate requests while loading. Failed refresh keeps displayed/cached data, marks error/freshness, and allows retry; `not_found` with no data shows river-not-found; known empty `stations: []` is a valid loaded-empty state. Preserve measurement vs generated vs fetch/cache timestamps distinctly.
- Different normalized API base swap cancels/invalidates river requests and clears river state (like map overview); same-normalized-base connection test preserves river state and in-flight same-base request. Selection changes do not implicitly alter River view; existing station cache/cover/recents behavior remains unchanged.

### Navigation and stack behavior

Entry points (confirmed: map card button + dashboard nav-row button):
- **Map preview card**: add a secondary River view button for the previewed station's non-empty water. It pushes `RiverPage` for that water without calling `selectStation`, so saved last/recents stay unchanged and Back returns to the preserved map viewport/preview. Disable/hide when water is unknown; keep existing Open details/close/favorite controls and touch targets intact.
- **Dashboard**: add a centered River view `Button` in the existing `navigationRow` between the upstream and downstream arrow `IconButton`s, for the current station's non-empty water, disabled/hidden when unknown/legacy-pending and while loading as appropriate. It pushes `RiverPage` without changing selection or dashboard state; Back returns to the same dashboard; existing upstream/downstream, favorite, pull-down menu, and touch layout remain intact.

Row selection:
- Call the existing `selectStation(id, name, water)` flow (persisting last station, recents dedupe/cap, favorites/quick access/cover update, cache-first summary load/refresh). If a `DashboardPage` exists below the current `RiverPage` (opened from dashboard), pop `RiverPage` back to that dashboard so it updates in place instead of stacking a second dashboard; if opened from the map (no dashboard below), push `DashboardPage`, so Back returns to `RiverPage` and then the map. Missing-station recovery from a selected row reuses existing dashboard/map-root clearing and stack cleanup.
- River view itself opens no station summary requests; only selecting a row triggers the normal summary flow.

### Documentation, localization, and release metadata

Add real German translations for River page title/context, status/direction labels, unavailable/empty/not-found/offline/error/refresh/accessibility strings, map preview action, and dashboard action; verify zero `unfinished` in `harbour-wasserspiegel-de.ts` and a clean committed build leaves both `.ts` catalogs unchanged. Update `README.md` with the waters endpoint usage, origin-to-mouth ordering, period P10D, base/water-scoped cache, offline/error/unknown behavior, and navigation entry points. Bump About version/changelog to `0.10.0` and RPM `Version: 0.10`/changelog (after cover-refresh 0.9; adjust if merged in opposite order). Keep `Requires`/permissions unchanged (no new dependency expected; `ureq`/serde/cache stack reused).

## Risks / Trade-offs

- **Arbitrary water names in URL/cache paths** -> pure UTF-8 percent-encoder for path segment; folded-key hash filename + envelope verification; tests for spaces, non-ASCII, slash/percent/punctuation and other-base/water misses.
- **Stale water/base response overwriting newer data or cache** -> dedicated river generation/water/client snapshot, ignore stale completions, explicit main-thread cache commit after validation; deterministic reversed-order/water/base tests.
- **404 ambiguity (unknown water vs wrong base vs missing station)** -> classify `water not found` as `not_found` without clearing selection; keep `route not found` config and `station not found` separate; test all three envelopes.
- **Map/dashboard stack duplication** -> stack-aware row selection (pop back to existing dashboard or push from map) and missing-station recovery tests; verify Back paths on device from both origins.
- **UI clutter on map preview/dashboard header** -> compact secondary/action placement, preserve existing controls/touch targets, German layout check; no new map gestures/overlays that steal pan/pinch.
- **Offline/empty river states could blank or mislabel data** -> preserve cached/displayed rows on refresh failure with explicit cached/offline notice; distinguish valid empty `stations: []` from `not_found`/network errors; test with temporary host block and cached/absent cache.
- **Rollback** -> additive endpoint/client/cache/page/actions and translations; removing feature leaves existing map/dashboard/cover behavior and other cache files intact; river cache files are ignored if feature removed.
