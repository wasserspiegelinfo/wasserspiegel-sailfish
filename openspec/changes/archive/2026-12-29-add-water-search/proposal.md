# Proposal

## Why

Issue #45 asks users to open River view for a waterway without first finding one of its stations on the map. Small rivers are hard to find on the Germany overview without zooming, and the map pull-down menu currently only offers **Search stations**. The app already loads and caches the complete station catalog, whose entries include the canonical `water` field, and the River view endpoint accepts any known water name, so no backend change is needed.

## What Changes

- Add a **Search water** item to the map pull-down menu that pushes a dedicated native Sailfish water-search page for the current map context without changing the selected station, recents, or map viewport/preview.
- Add a water search index/filter over the cached station catalog's distinct non-empty `water` names: before a query of at least two trimmed characters, show a few suggestions (distinct waters of favorite stations first, then random distinct catalog waters to fill, so cold start with no favorites still has options); for queries of at least two characters filter live by trimmed Unicode-case-folded substring using `unicode-casefold` (e.g. `strasse` ↔ `Straße`, not accent folding), preserve exact catalog spelling for the request, and keep results deterministic/alphabetical. Add pure Rust helper/tests plus controller invokables/properties reusing the existing base-scoped catalog cache/load lifecycle (cache-first, background refresh when stale, offline cached catalog supported; no per-water requests until selection).
- Add `WaterSearchPage.qml` with a native `PageHeader`/`SearchField`/list layout: page title **Search water**, favorite/cold-start suggested waters before filtering, live results, loading/empty/no-match/error states, pull-down catalog reload, and row selection that pushes `RiverPage.qml` with the chosen exact water name (`returnToDashboard: false`) while preserving search text/results on Back. Selecting a row does not change saved station, recents, favorites, quick access, or cover.
- Update README, About changelog/version (`0.11.0`), RPM version (`0.11`), and German translations for all new strings/results/error states; keep both translation catalogs clean.
- **Out of scope**: backend/API water-list endpoint changes; fuzzy/semantic search, search history/recents for waters; station search changes; map marker/zoom/geometry changes; selecting a station directly from water search; landscape support.

## Capabilities

### New Capabilities

- `water-search`: Catalog-derived distinct water-name index/filter, alphabetical/live search behavior, Safari-style native search page states, and opening River view without selecting a station.

### Modified Capabilities

- `map-landing-page`: Map pull-down menu gains a Search water entry that opens water search while preserving map state and without committing station selection.

## Impact

- **Code**: `rust/src/lib.rs` (pure `filter_waters` helper + FFI/tests); `rust/smoke/bridge_smoke.cpp` (deterministic catalog-water filter fixture); `src/appcontroller.{h,cpp}` (water search state/invokables/reuse catalog load); `qml/pages/WaterSearchPage.qml` (new page), `qml/pages/MapPage.qml` (pull-down item), `wasserspiegel.pro`; `translations/harbour-wasserspiegel{-de,}.ts`; `README.md`, `qml/pages/AboutPage.qml`, `rpm/wasserspiegel.spec`.
- **API/Network**: No new endpoint; reuses existing `GET /api/v1/stations` base-scoped cache/refresh and `RiverPage`'s existing `GET /api/v1/waters/{water}/overview?period=P10D` on selection; water search itself makes no network requests while filtering.
- **Users**: Can discover and open any active-station river from the map menu by name, including small rivers that are hard to locate on the map, without changing their selected station; offline cached catalog works.
