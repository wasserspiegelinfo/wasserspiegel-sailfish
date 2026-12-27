# Tasks

## 1. Rust summary navigation mapping, cache, and bridge

- [ ] 1.1 Add optional navigation fields for `upstream_same_water_station_id` and `downstream_same_water_station_id` on the raw summary station model with lenient/nullable parsing; map/validate them in `rust/src/domain.rs` so only valid non-legacy slug IDs become neighbor links and missing/null/empty/malformed/legacy values become unavailable. Add pure Rust unit tests covering valid slugs, missing/null/empty/whitespace, invalid syntax, uppercase/mixed-case legacy UUIDs, non-string shapes, and unchanged summary parsing. Verify with `cargo test --manifest-path rust/Cargo.toml --lib`.
- [ ] 1.2 Add optional nullable navigation link fields to the scoped `SerializableMetrics` cache with `#[serde(default)]`, keep the existing cache schema version, and add cache round-trip tests for present/absent/null links and older scoped cached summaries without these fields. Expose both IDs on `FfiStationMetrics` (empty string = unavailable), update conversion/tests, and extend `rust/smoke/bridge_smoke.cpp` to check mapped/cached navigation links. Verify with `task test`, `task lint`, and `task smoke` (requires `WASSERSPIEGEL_API`).

## 2. AppController navigation state and selection flow

- [ ] 2.1 Add `upstreamStationId`/`downstreamStationId` Q_PROPERTYs with `NOTIFY stationChanged` in `src/appcontroller.{h,cpp}`, populate them from `FfiStationMetrics` in `populateFromMetrics`, and clear them in `resetDisplayValues`/`clearSelectionForMissing`/API-base client-change resets so previous-station links never persist across selection or loading. Ensure same-station refresh preserves links until replacement/failure fallback. Verify with `task build` on a clean committed tree and inspect all NOTIFY/signals and reset paths.
- [ ] 2.2 Add an invokable neighbor-navigation handler that guards empty/same/legacy/invalid IDs, resolves neighbor name/water case-insensitively from in-memory catalog/map/bundled/recents/favorites metadata when available, and delegates to existing `selectStation` (so saved station, recents dedupe/cap, cache-first load, refresh generation, favorites/quick access, cover, and missing/error handling are reused). On successful network populate when metadata was initially unknown, reconcile any matching recent-station record with fetched name/water and persist/sync/emit recents/quick access. Verify with `task build`, `task test`, `task lint`, `task smoke`, and code review of rapid-tap/loading/error/legacy edge cases.

## 3. Dashboard navigation UI and translations

- [ ] 3.1 Add visible icon-only upstream/downstream arrow `IconButton`s to `qml/pages/DashboardPage.qml` near the header, using distinct left/right arrow icons (verify theme icons in SDK/device, fallback glyph if needed), accessible direction names/tooltips, touch-target sizing, disabled state when the corresponding ID is empty or while loading/legacy-pending, and call the controller navigation handler. Verify with `task build` on a clean committed tree and inspect layout/touch targets in portrait/landscape/German for header/favorite/menu/button overlap.
- [ ] 3.2 Add all new dashboard navigation strings (including icon-only accessible names/tooltips) to `translations/harbour-wasserspiegel-de.ts` with real German translations and sync `translations/harbour-wasserspiegel.ts`; verify German catalog has non-empty translations and zero `unfinished` markers before committing `.ts` updates ahead of `task build`.

## 4. Documentation and release metadata

- [ ] 4.1 Update `README.md` (dashboard upstream/downstream navigation, main-flow same-water-only behavior, endpoint/old-server/old-cache disabled behavior, offline cached navigation, recents/saved/cover/favorites integration and API summary fields), `qml/pages/AboutPage.qml` version/changelog to `0.8.0`, and `rpm/wasserspiegel.spec` `Version: 0.8`/`%changelog` matching the repo version convention; ensure no stale navigation/roadmap claims.

## 5. Integration and device verification

- [ ] 5.1 After all code/QML/translations/docs changes, run final offline/host checks on a clean committed tree: `task test`, `task lint`, `task smoke` (with `WASSERSPIEGEL_API`), `task build`, and `sfdk check`; fix failures before deploy.
- [ ] 5.2 Deploy to the Sailfish OS phone (`task deploy`) and verify: middle station both buttons enabled and navigate along a real river; river endpoints disable only missing direction; dashboard stays one page and Back restores preserved map viewport/preview; saved station, recents dedupe/cap/order, cover, favorites, quick access update on each move; neighbor metadata resolves from loaded catalog/map and reconciles when fetched summary arrives; old server/old cached summary shows disabled buttons; cached neighbor works offline and uncached offline neighbor shows error/empty without stale values; station-not-found neighbor clears selection and pops to map; loading/legacy-pending disables buttons and rapid taps do not race; API-base swap resets links; German labels/accessibility/touch targets/layout portrait/landscape; no regressions to map/GPS/picker/favorites/dashboard.
- [ ] 5.3 Review implementation and device findings against `docs/review-learnings.md`, apply or consciously rule out each relevant checklist item, add any new reusable lesson to `docs/review-learnings.md`, and confirm all tracked tasks are complete; then archive the change and re-validate specs.

## Workflow follow-up

- Run plan/PR review using the project review workflow and address findings before merging.
- Archive the change after implementation, device verification, and review fixes; re-validate specs with `openspec validate add-station-navigation --strict`.
