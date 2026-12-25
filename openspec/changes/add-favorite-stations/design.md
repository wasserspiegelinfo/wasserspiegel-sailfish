# Design

## Context

See `proposal.md` — Why. The app already persists the selected station and recent stations in `settings.ini` under the Sailfish-writable `QStandardPaths::AppConfigLocation` path, and exposes them through `AppController` (`src/appcontroller.{h,cpp}`). Recent-station migration is a pure Rust state machine in `rust/src/migration.rs` exposed through the `cxx` bridge; it resolves legacy PegelOnline UUIDs against catalog `external_ids` case-insensitively, hides unresolved legacy entries while the catalog is unknown, and only rewrites persisted recents once a catalog is available.

The map landing page (`qml/pages/MapPage.qml`) renders `appController.quickAccessStations` in a single horizontal `SilicaListView` capped at three entries (saved last, then visible recents, then up to two suggested stations when empty). `DashboardPage.qml` has a `PageHeader` + `PullDownMenu`; `StationPickerPage.qml` renders search, nearby, and recent rows; the map preview card is in `MapPage.qml`. There are currently no favorite models, toggles, or favorites page.

## Goals / Non-Goals

**Goals:**
- Local, offline-capable favorites with metadata (ID/name/river), star toggles on dashboard, map preview card, and picker rows, plus a Favorites list page reached from the map menu.
- Safe migration of legacy UUID favorites using the existing pure Rust seam and the new catalog mapping, without summary requests using legacy IDs.
- Explicit unavailable-favorite state (kept and removable, never auto-deleted), offline behavior from cached/bundled/stored metadata, and reactive UI updates across all surfaces.
- Minimal, testable changes consistent with existing QSettings/Rust/C++/QML patterns; German translations and device verification.

**Non-Goals:**
- Backend accounts, sync, sharing, server-side favorite APIs, or new network requests.
- Changes to dashboard readings/graph or adding a picker favorites section.
- GPS/location permission changes; reusing existing locate/coordinate rules only.

## Decisions

### Favorites model and local persistence

Store favorites in QSettings key `stations/favorites` as a `QVariantList` of maps `{id, name, water}`, matching the existing recent-station record shape (`FfiRecentStation`) so migration can share its Rust helpers. Order is most-recently-favorited first. Use the existing `AppController` `QSettings` instance (`settings.ini` under the sandbox-safe config path) and call `m_settings.sync()` after every add/remove/migration rewrite. Validate on load: ignore non-list storage and malformed entries (non-map, missing/empty ID), preserve valid entries, and normalize storage on the next save. Do not store coordinates, timestamps, API bases, or account state. Alternatives considered: storing only IDs (rejected: cannot show offline/remove-unavailable metadata without catalog) or a separate JSON file (rejected: QSettings path/persistence is already established and synced).

### Rust legacy migration for favorites

Extend `rust/src/migration.rs` with a pure favorites migration entry point reusing `is_legacy_uuid` and the case-insensitive `find_by_external_id` logic (`pegelonline` preferred). Input is the persisted favorite records plus optional catalog; result carries the visible favorites, `catalog_applied` flag, and whether unresolved legacy entries remain hidden. Rules:
- Catalog unavailable: leave persisted favorites untouched; return non-legacy records unchanged (deduplicated preserving order) and hide legacy UUID entries.
- Catalog available: resolve legacy UUIDs to catalog slug IDs/name/river, drop unresolved legacy UUIDs, keep non-legacy slug records even when absent from the catalog, and deduplicate by resolved ID preserving earliest order.
- Add Rust unit tests for lowercase/uppercase/mixed-case UUIDs, `pegelonline` preference, collision dedupe/order, pending legacy hiding, unresolved legacy removal, missing slug retention, and non-favorite/no-catalog cases. Expose via the `cxx` bridge (reusing `FfiRecentStation` and a small result struct) and update `rust/smoke/bridge_smoke.cpp` plus `task test`, `task lint`, `task smoke`.

C++ keeps two lists analogous to recents: persisted `m_favoriteStations` (may contain legacy IDs until resolved) and visible display favorites with `available` state. On startup load favorites, run migration with cached-catalog availability, and if legacy entries remain pending trigger `ensureStationListLoaded()`; on network catalog success run migration and persist if `catalog_applied`. On catalog failure keep pending legacy entries hidden and never rewrite persisted data. Never call summary/cache with an unresolved legacy favorite ID (same guard pattern as recent/selection migration).

### Controller API, availability, and quick-access integration

Add `Q_PROPERTY(QVariantList favoriteStations ... NOTIFY favoritesChanged)` with visible entries `{id, name, water, available}` (including unavailable slug favorites, excluding hidden pending legacy entries), `Q_PROPERTY(QVariantList favoriteIds ... NOTIFY favoritesChanged)` (visible IDs for reactive QML star bindings), `Q_INVOKABLE bool isFavorite(const QString &id) const`, and `Q_INVOKABLE void toggleFavorite(const QString &id, const QString &name, const QString &water)` / `Q_INVOKABLE void removeFavorite(const QString &id)`. Toggling an existing ID removes it; otherwise prepend the record. Match IDs case-insensitively for favorite membership/removal consistent with identifier lessons; reject empty IDs and never persist unresolved legacy UUIDs from UI actions (resolve first when catalog is available, otherwise no-op/hide). Every mutation updates storage + sync, recomputes availability/visible favorites, rebuilds quick-access entries, and emits both `favoritesChanged` and `quickAccessChanged` (all bound properties have their own NOTIFY group; avoid only emitting one group).

Availability rule: only a successful complete **network** station catalog fetch (`fetch_stations` success) establishes the authoritative current catalog for marking missing slug favorites unavailable; cached catalog loading may migrate legacy IDs but does not mark favorites unavailable. If a usable network catalog settles and omits a stored slug favorite, mark `available=false` while keeping it stored; if a later successful fetch contains it, flip `available=true`. On offline startup, catalog failure, or before catalog load, stored slug favorites stay `available=true` and render from stored/cached/bundled metadata. On API-base/client swap, clear catalog/availability state so favorites remain available/preserved (local user data is not server-scoped) until the new server's catalog fetch settles; recompute/emit quick access and favorites changes.

Quick access rebuild order: saved last station (when not legacy-pending), visible recents, then visible favorites (most-recently-favorited first) filling remaining slots, deduplicated across all three sources and capped at the existing three total; if still empty show the existing up-to-two suggested stations. Favorite quick-access items carry `isFavorite`/`available` fields for the delegate; favorites beyond the cap stay on the Favorites page. Rebuild on favorite mutation/migration, successful catalog fetch (availability), and client swap; keep existing suggestion/offline behavior.

### QML surfaces and Favorites page

- **DashboardPage**: wrap/augment the header so a visible star `IconButton` sits beside the `PageHeader` title (not overlapping long titles), shown only for a selected station. Star state binds to `appController.favoriteIds` (NOTIFY `favoritesChanged`), and tap calls `toggleFavorite(stationId, stationName, water)`.
- **Map preview card**: add a star `IconButton` beside the existing close button, adjusting title width; state binds to `previewStation.id`, tap toggles using preview metadata and never closes the preview/commits selection.
- **StationPickerPage**: add a trailing star `IconButton` to each row (search, nearby, recent), adjusting name/distance layout so content does not overlap; state uses `favoriteIds`; tapping toggles only and never selects/closes the picker. Keep rows accessible/touch-sized.
- **FavoritesPage** (`qml/pages/FavoritesPage.qml`, add to `wasserspiegel.pro` DISTFILES): map PullDownMenu gets **Favorites**, pushing the page with a reference/callback to the map page for locate. Lists `appController.favoriteStations` in stored order with `ListItem` rows showing name/river, unavailable indication, always-visible remove/unfavorite `IconButton`, and a locate `IconButton` only when the station has finite coordinates in current `appController.mapStations`/map data. Primary tap commits and pushes the dashboard only when `available`; unavailable rows are visually disabled and ignore primary taps. Locate calls the map page's existing locate/center/highlight/preview behavior and pops back to the map. Show a `ViewPlaceholder`/empty message when there are no visible favorites. Update on `favoritesChanged`; works offline.
- **Map quick-access delegate**: show unavailable favorite chips disabled for primary open (no dashboard commit), with a remove/unfavorite `IconButton` and no/hidden locate; include the extra action in width calculations. Available favorite chips use the existing primary-tap-opens-dashboard and locate-if-coordinates behavior. Keep map gestures/menu ownership unchanged.
- Use Sailfish theme favorite/star icon if present in the SDK/device theme, otherwise an accessible star glyph in a native `IconButton`; verify on device. Provide non-color filled/outline state and accessible name/tooltip for add vs remove, and keep touch targets at least the existing `Theme.itemSizeSmall`/platform pattern used by nearby buttons.

### Translations, docs, and verification

Add every new favorites string to `translations/harbour-wasserspiegel-de.ts` with real German text and sync `translations/harbour-wasserspiegel.ts` (template entries may remain unfinished; `lupdate` rewrites catalogs during build, so commit `.ts` changes before `task build --prepare`). Update `README.md` (remove roadmap item "Multiple favourites (issue #7)", document favorites/map strip/favorites page/offline/unavailable behavior), `qml/pages/AboutPage.qml` copy/version/changelog (0.6.0), and `rpm/wasserspiegel.spec` version/changelog as the next release. Keep `docs/review-learnings.md` checklist applied: NOTIFY groups for every bound property, explicit sync and sandbox persistence, case-insensitive legacy IDs with uppercase tests, full requirement reconciliation in the map delta, offline test seams in Rust, valid compile ordering, list/flag contracts documented (`favoriteStations` fields), and device QML runtime checks.

## Risks / Trade-offs

- **Availability depends on a successful network catalog fetch; cached/offline catalog can be stale** -> Do not mark favorites unavailable from cache/failure; keep them usable/removable offline; refresh catalog later re-evaluates availability. Document the behavior in the README/About copy.
- **Pending legacy favorites hidden until catalog loads; if catalog never loads they stay hidden** -> Persist unchanged, trigger catalog load/retry, never send UUID to summary; show non-legacy favorites meanwhile. Migration is unit-tested offline.
- **Map quick-access cap hides favorites beyond three when last/recents fill slots** -> Per product decision, the Favorites page lists all favorites; keep strip compact and ensure menu entry always reachable.
- **Star icon may not exist in the Sailfish theme / title overlap on small screens** -> Verify theme icon in SDK/device, use accessible fallback glyph; measure header/row/card widths and test in German/landscape.
- **QML binding/visibility bugs not caught by compilation** -> Emit both `favoritesChanged`/`quickAccessChanged` after every state change, verify state sync across pages, picker star vs row tap, favorites page locate/pop, unavailable chip removal on device; test restart persistence and offline mode.
- **Client/base swap and local favorites** -> Preserve favorites as local data, reset availability until the new catalog fetch, rebuild quick access/favorites; test switch back and unavailable favorites.
- **Rollback** -> Additive QSettings key and QML pages; removing the feature leaves an unused settings key (no migration/cache format break); legacy migration only rewrites favorites as specified.

## Migration Plan

1. Rust favorite migration helper/FFI + unit tests + bridge smoke (`task test`, `task lint`, `task smoke`).
2. C++ persistence/state/API/availability/quick-access rebuilds/migration hooks + build checks.
3. QML dashboard/preview/picker toggles, map quick-access chips/menu, new FavoritesPage + `.pro` registration; build check.
4. German `.ts` translations/template sync, README/About/RPM docs/version; clean-tree `task build` + `sfdk check`.
5. Device verification matrix (toggles, persistence/restart, migration injection, removal/list page, unavailable state, quick-access order/cap/dedupe/suggestions, locate, offline, German/accessibility), review-learnings reconciliation, archive change.
