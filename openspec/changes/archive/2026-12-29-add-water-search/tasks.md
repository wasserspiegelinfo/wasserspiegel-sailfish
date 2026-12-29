# Tasks

## 1. Rust water-name index, filter, and suggestions

- [x] 1.1 Add pure Rust helper(s) deriving distinct non-empty trimmed catalog `water` names, sorting alphabetically with Unicode case-fold ordering, preserving exact catalog spelling, filtering by Unicode case-folded substring for queries of at least 2 trimmed characters (case folding only, not accent folding; e.g. `strasse` ↔ `Straße`, `mul` does not match `Mül`), and building `Suggested waters` for short queries capped at 5 total: resolve favorite **station IDs** against current catalog rows using those rows' exact water names, favorite order, skip absent favorites, dedupe repeated exact names without merging case-distinct catalog names (`Rhein` vs `RHEIN`), then seeded random fillers excluding listed waters. Add deterministic Rust unit tests for dedupe/trim/empty skipping, favorite priority/absent favorite/case collision/more-than-five favorites/random fill/no duplicates/cold start/seed determinism, mixed-case/fold matching, substring matches, no matches, and order/spelling preservation. Expose the single local helper via cxx, add a deterministic fixture check to `rust/smoke/bridge_smoke.cpp`, and verify `task test`, `task lint`, and `task smoke`.
- [x] 1.2 Add controller-facing FFI only if a second operation has a concrete caller (no persistent index/new endpoint/cache format); keep existing station catalog cache/base semantics unchanged.

## 2. Controller water-search state and catalog lifecycle

- [x] 2.1 Implement `Q_PROPERTY(QVariantList waterSearchResults ... NOTIFY waterSearchResultsChanged)`, `waterSearchShowingSuggestions`, `waterSearchRefreshing`, dedicated catalog outcome state (loading/ready/failed + local error/retry), `Q_INVOKABLE onWaterSearchOpened()`, `onWaterSearchActivated()`, `searchWaters(query)`, and `reloadWaterSearchCatalog()` in `src/appcontroller.{h,cpp}`. Do not rely only on shared `stationListReady`/global `error`/`stationsLoading`: emit/update settled outcome for cached load, network success, stale-cache failure, no-cache failure, and base-swap reset, guarded by catalog generation/base snapshot so stale outcomes cannot publish old-base waters. `onWaterSearchOpened()` triggers catalog load once (cache-first/stale refresh) and initializes one per-page suggestion seed; `searchWaters()` is strictly local: `""`/`" R "` etc use suggestions with that seed, 2+ chars filter alphabetically, typing never triggers catalog fetch/retry; explicit Reload calls reload; catalog settlement recomputes current query/suggestions with same seed and emits.
- [ ] 2.1a Verify controller acceptance paths: `task build`/code review; Rust tests for `""`, `" R "`, `" Rh "` and BOM trim-mode consistency; device verified no-cache failure → Reload success and stale-cache failure retaining results; still unexercised: base swap while covered and typing-after-failed-load no-retry explicitly on device (covered by code review).
- [x] 2.2 Verify selecting a water does not call `selectStation` or mutate saved station, recents, favorites, quick access, or cover; water search and River view initiate no per-station summary requests for their rows before a River view station is selected (existing catalog-completion legacy migration refresh remains unchanged); catalog offline cache works. Device verified saved station unchanged and offline cached catalog suggestions; code review covers other state/no-summary invariants.

## 3. Water search page and map menu

- [x] 3.1 Add `qml/pages/WaterSearchPage.qml` (native Silica fixed header `PageHeader { title: "Search water" }`, `SearchField` placeholder `Water name, e.g. Rhein`, `SilicaListView` name-only rows, `Suggested waters` section for 0–1 trimmed characters with favorite-first + random fillers, live local filtering for 2+, page-local loading/no-match/no-catalog/error+Reload states, pull-down Reload water list, SearchField focus retained above list overlay, long-name fade with full accessible name). Result rows SHALL be accessible/focusable with the same guarded open action for touch and `Accessible.onPressAction`; page owns query/seed/results across Back, calls `onWaterSearchOpened()` once per page instance, invalidation/recompute on settled catalog/base change without rerolling unchanged suggestions, and pushes `RiverPage.qml` with exact `requestedWater`, `returnToDashboard: false` without selection changes. Register in `wasserspiegel.pro`; verify `task build` and device runtime.
- [x] 3.2 Add **Search water** item to `MapPage.qml` pull-down menu next to Search stations.
- [ ] 3.2a Verify map-menu acceptance: device verified opening Search water from the map menu, Search → River → Back preserving query/results; still unexercised on device: preserved map viewport/preview, Map → Search water → River view → Dashboard Back stack, base change while covered, and German-locale layout/touch/accessibility (covered by code review/spec).
- [x] 3.3 Add real German translations for all new UI labels (including `Suggested waters`, menu/page/placeholder/loading/no-match/no-catalog/reload/accessibility strings) while keeping catalog water names verbatim; sync `translations/harbour-wasserspiegel.ts`; run clean-tree `task build`/`lupdate`, ensure zero `unfinished` in German catalog, commit and verify final clean-tree build leaves both catalogs unchanged.

## 4. Documentation and release metadata

- [x] 4.1 Update `README.md` (map Search water entry, catalog-derived distinct waters, `Suggested waters` favorite-first + random cold-start fillers, local Unicode-case-folded filtering, offline cached catalog, no selection change, River view Back stack) and bump `qml/pages/AboutPage.qml` changelog/version to `0.11.0` and `rpm/wasserspiegel.spec` `Version: 0.11`/`%changelog` with real German changelog translations; ensure no stale docs.

## 5. Integration, review, and device verification

- [x] 5.1 On a clean committed tree run `task test`, `task lint`, live `task smoke` against `WASSERSPIEGEL_API=https://api.wasserspiegel.info`, `task engine:rust`, `sfdk -c no-fix-version build --prepare`, `task check`/`sfdk check`, and `openspec validate add-water-search --strict`.
- [ ] 5.2 Deploy (`task deploy`, relaunch) and verify on device: map pull-down shows Search water and opens page with favorite/cold-start suggestions capped at 5 (no long initial list; cold start with no favorites shows random fillers); clearing query/Back from River view does not reroll suggestions; live filtering after at least 2 characters by partial/mixed-case/Unicode name (including a small river) and typing after failed load does not retry; no-match/loading/no-cache-error/Reload success/stale-cache error/base-change while covered states; selecting a water opens River view for a river without finding a map station; selected station/recents/favorites/cover unchanged; Back stack Map → Search water → River view → Dashboard returns preserving query/suggestions/results/map; offline cached catalog works; water search/River view initiate no per-station summary requests for their rows; manual catalog reload; German layout/accessibility, SearchField focus retained while results change, touch/assistive activation (`Accessible.onPressAction`) or documented OS limitation, long-name truncation; record evidence and unexercised paths honestly.
- [x] 5.3 Review against `docs/review-learnings.md`, add reusable lessons, ask GPT Sol and open-code-review to review implementation PR, address findings, strict validate, merge, archive change and validate resulting specs.

## Workflow follow-up

- Use planning PR `Refs #45`; implementation PR `Closes #45`.

## Verification notes (in progress)

- Offline/unit/build checks passed on implementation tip `a33a4fb` (review fixes included,
  including stale-cache migration completeness and positive UUID-rewrite persistence):
  `task test` (unit + fixture tests), `task lint`, live `task smoke` against
  `https://api.wasserspiegel.info` (including deterministic water suggestion/fold filter
  fixtures and station-cache store/load round-trip), `task engine:rust`,
  `sfdk -c no-fix-version build --prepare` (`harbour-wasserspiegel-0.11-1.aarch64.rpm`),
  clean-tree `lupdate` left both translation catalogs unchanged with 0 unfinished German
  entries, and `openspec validate add-water-search --strict` passed. Earlier `sfdk check`
  passed Harbour validation (only the pre-existing rpmlint `explicit-lib-dependency
  libkeepalive` warning).
- Device (Sailfish OS 5.1, aarch64, `harbour-wasserspiegel-0.11-1`, relaunched process after
  install) verified via SSH touch/key injection and screenshots:
  map pull-down **Search water** opens the page with title/placeholder and **Suggested waters**
  capped at 5 (favorite `RHEIN` first, then seeded random catalog fillers `WARNOW`,
  `ITTER ZUR EDER`, `ILM`, `OHRE`); typing `rhein` filters alphabetically to `RHEIN`,
  `RHEIN-HERNE-KANAL`, `RHEINSBERGER GEWÄSSER` with SearchField focus retained; typing
  `strasse` matches `...WASSERSTRASSE` names (case folding, exact catalog spelling kept);
  `xyz` shows `No matching waters`; tapping a row opens River view for `RHEIN` without
  changing the saved station (`rhein-mainz` before/after); Back returns to the same query
  and results; clearing the field preserves the same suggestion seed/order.
- Device offline/error states verified: cached catalog shows suggestions offline; aged
  catalog with blocked API shows cached suggestions plus `Could not refresh water list ·
  showing cached waters` and Retry; missing cache with blocked API shows `Could not load
  water list` + detail + Reload; restoring network and tapping Reload in the same page
  clears the error and repopulates suggestions. App debug log has no QML errors.
- Still unexercised on device (covered by Rust tests/code review only): base-change while
  covered, German-locale screen layout, actual screen-reader activation, pull-down reload,
  long-name truncation, and preserved map viewport/preview / Dashboard Back-stack flow;
  5.3 GPT Sol findings were addressed in review-fix commits (final confirmation: no remaining
  BLOCKER/HIGH/MEDIUM findings; stale-cache migration fixes including persisted positive
  UUID rewrites in `a33a4fb` have deterministic migration tests and SDK build coverage);
  open-code-review reported 0 findings. Base-switch cache-miss/action device tests remain
  unexercised and the acceptance checkboxes above remain open for honesty; PR #47 merged as
  `b661647`, change archived as `2026-12-29-add-water-search`, and resulting specs validated.
