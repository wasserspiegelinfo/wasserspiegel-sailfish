# Tasks

## 1. Rust water-name index and filter

- [ ] 1.1 Add pure Rust `filter_waters(stations: &[FfiStationSummary], query: &str) -> Vec<String>` (or equivalent) deriving distinct non-empty trimmed catalog `water` names, sorting alphabetically with Unicode case-fold ordering, preserving exact catalog spelling, filtering case/diacritic-insensitively via substring with `unicode-casefold` for queries of at least 2 trimmed characters, and building favorite-first + seeded random-fill suggestions capped at 5 total for short queries; add deterministic Rust unit tests for dedupe/trim/empty skipping, favorite priority/absent favorite skipping/random fill/no duplicates/cold start/seed determinism, mixed-case/fold matching (e.g. `strasse` ↔ `Straße`), substring matches, no matches, and order/spelling preservation. Expose it through cxx (using the catalog summaries/FFI or a water-names slice), add a deterministic fixture check to `rust/smoke/bridge_smoke.cpp`, and update/verify with `task test`, `task lint`, and `task smoke`.
- [ ] 1.2 Add a small controller-facing FFI surface/tests if needed for water-name extraction from the existing cached catalog (no new network endpoint/cache format), including empty-catalog/unavailable behavior; keep existing station catalog cache/base semantics unchanged.

## 2. Controller water-search state

- [ ] 2.1 Add `Q_PROPERTY(QVariantList waterSearchResults ... NOTIFY waterSearchResultsChanged)` and invokables `onWaterSearchOpened()`/`searchWaters(const QString &query)` in `src/appcontroller.{h,cpp}`, reusing `ensureStationListLoaded()` (cache-first, stale background refresh, existing loading/error/retry semantics) and recomputing results when the catalog settles; expose alphabetical all-waters results for empty query, live filtering for non-empty query, preserve exact water spelling, and make no network calls while typing; build `waterSearchSuggestions`/equivalent from favorite station waters (matched to catalog spelling) plus random catalog fillers for short/empty queries. Verify with `task build`/code review of catalog loading/failure/stale/refresh and signal ordering.
- [ ] 2.2 Verify selecting a water does not call `selectStation` or mutate saved station, recents, favorites, quick access, or cover; no station summary requests occur before opening a River view row; catalog offline cache works. Verify with code review/device checks.

## 3. Water search page and map menu

- [ ] 3.1 Add `qml/pages/WaterSearchPage.qml` (native Silica fixed header `PageHeader { title: "Search water" }`, `SearchField` placeholder, `SilicaListView` result rows, suggested waters section for short/empty queries (favorite-first + random cold-start fillers), live search, loading/no-match/no-catalog/error states, pull-down Reload water list, search field above list overlay, touch/accessibility names, long-name truncation); page owns search text/results across Back, calls controller search/opening lifecycle, and row tap pushes `RiverPage.qml` with exact `requestedWater`, `returnToDashboard: false` without selection changes. Register in `wasserspiegel.pro`; verify `task build` and device runtime.
- [ ] 3.2 Add **Search water** item to `MapPage.qml` pull-down menu next to Search stations; verify it pushes water search without changing map selection/viewport/preview and Back returns to preserved map; verify stack Map → Search water → River view → Dashboard and Back restores search query/results and map. Verify layout/touch/accessibility in portrait/German.
- [ ] 3.3 Add real German translations for all new menu/page/placeholder/empty/loading/reload/accessibility strings and sync `translations/harbour-wasserspiegel.ts`; run clean-tree `task build`/`lupdate`, ensure zero `unfinished` in German catalog, commit and verify final clean-tree build leaves both catalogs unchanged.

## 4. Documentation and release metadata

- [ ] 4.1 Update `README.md` (map Search water entry, catalog-derived distinct alphabetical waters, live Unicode-aware filtering, offline cached catalog behavior, no selection change, River view Back stack) and bump `qml/pages/AboutPage.qml` changelog/version to `0.11.0` and `rpm/wasserspiegel.spec` `Version: 0.11`/`%changelog` with real German changelog translations; ensure no stale docs.

## 5. Integration, review, and device verification

- [ ] 5.1 On a clean committed tree run `task test`, `task lint`, live `task smoke` against `WASSERSPIEGEL_API=https://api.wasserspiegel.info`, `task engine:rust`, `sfdk -c no-fix-version build --prepare`, `task check`/`sfdk check`, and `openspec validate add-water-search --strict`.
- [ ] 5.2 Deploy (`task deploy`, relaunch) and verify on device: map pull-down shows Search water and opens page with favorite/cold-start suggestions (no long initial list; favorites first + random fillers, cold start with no favorites still shows a few); live filtering after at least 2 characters by partial/mixed-case/Unicode name (including a small river); no-match/loading/no-catalog states; selecting a water opens River view for a river without finding a map station; selected station/recents/favorites/cover unchanged; Back stack Map → Search water → River view → Dashboard returns preserving query/results/map; offline cached catalog works; no station summary requests before a River row; manual catalog reload; German layout/accessibility/long-name truncation; record evidence and any unexercised paths honestly.
- [ ] 5.3 Review against `docs/review-learnings.md`, add reusable lessons, ask GPT Sol and open-code-review to review implementation PR, address findings, strict validate, merge, archive change and validate resulting specs.

## Workflow follow-up

- Use planning PR `Refs #45`; implementation PR `Closes #45`.
