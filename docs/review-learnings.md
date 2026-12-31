# Review Learnings

Accumulated reusable lessons from plan and code reviews. The purpose is to stop repeating
mistakes: read this file before planning, designing, or implementing any task, map relevant
lessons into the plan/specs/tasks, and add new reusable findings after each review.

## How to use this file

- **Before planning or implementing:** read the checklist below and this file's findings,
  especially areas touched by the change (transport, cache, settings, migration, FFI, QML,
  build).
- **In OpenSpec artifacts:** turn applicable lessons into testable requirements/scenarios
  and task verification steps; do not leave them as vague prose.
- **After a plan or PR review:** add new reusable lessons under a dated/source heading.
  Capture the general rule, not just the one-off fix.
- **Before archiving/finishing:** check that every relevant lesson was either applied or
  consciously ruled out.

## Pre-planning / pre-implementation checklist

- [ ] **Nullable/sentinel values survive serialization:** verify in-memory missing-value
      sentinels (for example `NaN`) have explicit cache representations and round-trip tests,
      including every nullable field.
- [ ] **Caches are versioned and complete:** incompatible legacy files are ignored/cleaned up;
      partial network results never replace a complete cached payload; cache preserves fields
      needed by offline logic (e.g. external ID mappings and timestamps).
- [ ] **Legacy identity migration is ordered safely:** never call new endpoints with an
      unmigrated legacy ID; model migration as a testable state machine
      (`Resolved`/`Unresolved`/`Pending`); handle offline/pending and recent entries.
- [ ] **Generic errors are not mistaken for entity-not-found:** distinguish route-not-found
      (wrong base URL) from entity-not-found; normalize base URLs; clear user state only on a
      genuine entity-not-found outcome.
- [ ] **Case-insensitive identifiers compare consistently:** UUIDs/keys matched
      case-insensitively everywhere they are validated or looked up, with uppercase tests.
- [ ] **Tests exercise the branch they name:** avoid duplicate assertions that fail on an
      earlier guard; assert the specific branch/error targeted by the test.
- [ ] **Errors are typed across boundaries:** native/FFI/API consumers classify errors by stable
      kind, never by matching human-readable text; invalid-request and configuration errors are
      distinct.
- [ ] **Pagination fails closed:** dedupe by ID, cap page attempts, treat short/empty/no-progress
      pages or mid-pagination errors as incomplete errors; do not cache partial lists.
- [ ] **Transport edge cases are explicit:** authless requests omit auth headers, HTTPS-only,
      redirects return an explicit redirect error, base path normalization is tested.
- [ ] **Settings override semantics are defined:** persist only real overrides (empty/default
      resets), validate stored overrides on startup with a clear fallback/notice, and keep the
      previous working client when a new URL fails validation/testing.
- [ ] **Loading/empty transitions reset state:** changing selection clears stale fields to
      unavailable/empty instead of showing `0` or the previous entity; loading indicators match.
- [ ] **Notify affected QML property groups:** recomputing derived state emits every relevant
      NOTIFY signal (for example both `stationChanged` and `graphSeriesChanged`).
- [ ] **Persist settings inside the sandbox whitelist:** QSettings paths/backing files are
      writable under Sailjail and writes are synced explicitly; restart persistence is verified.
- [ ] **Time semantics are separated:** measurement timestamp and fetch/cache timestamp are
      distinct fields, labels, and cache values; tests cover them separately.
- [ ] **Test seams are achievable offline:** HTTPS-only clients need pure URL/request/error/
      pagination seams rather than plain-HTTP mocks; logic with branches (migration, settings)
      belongs in host-testable Rust rather than untested C++.
- [ ] **Task/compile ordering is valid:** each task's verification command must be achievable
      at that point in the sequence; group interdependent compile-breaking changes into one
      compiling unit or relax intermediate verifications.
- [ ] **Hidden backend behaviors are documented/handled:** inactive records in lists, changed
      metric semantics, search scope differences, backend message shapes.
- [ ] **Upkeep is planned:** German translations contain real strings (not just `lupdate`
      placeholders), UI banners/placeholders and Taskfile descriptions are updated, SDK engine
      setup changes are documented, and rollback limitations are explicit.
- [ ] **Review claims are verified before planning:** check live `/healthz`, response headers/body,
      and source commit history; never infer deployed version from missing fields, and re-check
      live API state before implementation.
- [ ] **Independent request streams have separate generation/loading state:** client swaps reset
      loading and start a fresh fetch; stale completions are discarded by a dedicated counter.
- [ ] **Every network fetch has bounded timeouts and graceful failure:** clear loading state, show
      retry/error, keep cached or fallback data, never hang or cache partial results.
- [ ] **Removed behavior is reconciled across every capability spec:** scan all specs for
      contradictory scenarios (for example demo data) and patch via MODIFIED deltas; do not edit
      base specs directly in a pending change.
- [ ] **List/flag contracts are explicit in design/tasks:** never claim a `QVariantList` carries a
      top-level flag; separate top-level properties from per-item fields and document the shape.
- [ ] **Map/flickable gesture ownership is explicit:** decide how PullDownMenu/pull-down and map
      pan/pinch coexist and verify it on the target device.

## From plan review — `migrate-to-rust-api` (Opus 5.5)

### Serialization, cache, and offline data

- **`serde_json` cannot round-trip NaN.** `f64::NAN` serializes as `null` but deserializing
  `null` into `f64` fails, silently breaking offline cache loads. Keep NaN as an in-memory
  sentinel only; serialize nullable cache fields as `Option<f64>` and round-trip test missing
  values in every nullable field.
- **Cache must retain migration data.** Cached station entries need `external_ids` (and cached
  metrics need measurement/fetch timestamps) or offline migration/display cannot work.
- **Delete/ignore legacy cache files explicitly.** When changing cache formats, clean up old
  files once at startup rather than only reading new paths.
- **Do not cache partial catalogs.** Strict pagination errors must propagate; only complete
  successful catalog loads may overwrite cached/in-memory data.

### Legacy ID/settings migration and errors

- **Do not hit new endpoints with legacy IDs before migration.** A legacy UUID passes character
  validation and returns 404 from summary, which could trigger clearing before the catalog is
  loaded. Migration needs a pure, tested state machine; while pending, skip cache/summary
  calls and hide/disable unresolved recent entries.
- **404 is ambiguous.** A wrong base URL (especially one already ending in `/api/v1`) returns
  `route not found`, not `station not found`. Normalize base paths and classify error bodies;
  clear saved selection only for genuine station-not-found outcomes.
- **Never classify errors by substring in native glue.** Expose stable error kinds across the
  FFI boundary; distinguish configuration, invalid-request, station-not-found, rate-limit,
  auth, and server errors. C++ should not grep `Display` text.
- **Settings overrides need lifecycle rules.** Persist only non-default valid overrides; empty
  means default; invalid stored overrides fall back with a notice; failed save/test must keep
  the previous working client.

### Transport and pagination

- **Make redirects explicit.** With redirects disabled and HTTP status not treated as error, a
  3xx can surface as a parse error; map 3xx to an intentional unexpected-redirect error.
- **Bound and verify pagination.** Deduplicate by ID (concurrent catalog changes can shift
  rows), cap page attempts, and fail closed on short/empty/no-progress pages or mid-page
  errors.
- **Check backend search/field semantics before reusing them.** The API `q` searches name/ID
  only (not river), trend values are API-computed deltas (not point-to-point), and lists may
  include inactive entities that return no observations. Document/handle these behaviors.
- **Time labels need the right timestamp.** Measurement timestamp (`latest.timestamp`) and
  fetch/cache timestamp are different; expose both and test which UI label uses which.

### Testability, task sequencing, and verification

- **HTTPS-only clients cannot be tested with plain HTTP mocks.** Split pure seams: error
  mapping, URL building, request building (assert no auth), and page-fetch abstraction for
  fake pagers; use fixtures and an ignored live smoke test for real network behavior.
- **Move branchy logic out of untested C++.** A pure Rust `migrate_selection` function with
  unit tests is better than C++ logic verifiable only through a full SDK build/device.
- **Task verifications must be runnable at their point in the sequence.** Changing models,
  client signatures, and FFI signatures breaks compilation until all are updated; combine into
  a compiling change unit or adjust intermediate checks.
- **Reset state when switching stations.** Set all display fields (level, trends, location,
  history, timestamps) to unavailable/empty during loading; never show `0 cm` or previous
  station metadata. Define behavior after clearing a missing selection (demo data, banner,
  cover placeholder).
- **Plan UI/doc upkeep explicitly:** update configuration banner copy, add actual German
  translations, refresh Taskfile descriptions, note SDK engine setup changes when forwarded
  environment variables change, and state rollback prerequisites/limitations.


- **Keep page headers above Sailfish list overlays.** Moving a focused `SearchField` out of a
  `SilicaListView` header fixes focus loss when the model changes, but the header must also sit
  above the list/PullDownMenu overlay (`z`) or taps never reach the field. Verify the full search
  term types with focus retained on device.

## From code reviews (OCR on PR #1)

- **Identifiers with case-insensitive semantics need case-insensitive comparison.** UUIDs
  detected by `is_legacy_uuid` accept uppercase/mixed-case hex; matching them with `==`
  against catalog `external_ids` leaves valid legacy selections unresolved (and can drop
  recents). Use `eq_ignore_ascii_case` consistently and test uppercase/mixed-case IDs.
- **Tests must actually reach the branch they claim to cover.** A pagination test named
  “deduplicates and caps pages” duplicated an earlier no-progress case and never entered the
  page-cap branch because it tripped an earlier check. Design test fixtures so each test
  reaches its target condition and assert the specific error/message branch.

## From device testing — `migrate-to-rust-api` (Sailfish phone)

- **Emit every bound property's NOTIFY signal after recomputing derived data.** The live
  station populated level/trends but the graph stayed at default empty bounds because
  `populateFromMetrics()` emitted `stationChanged` but not `graphSeriesChanged`; QML bindings
  for `seriesPoints`/`seriesMin`/`seriesMax` only refresh on their own NOTIFY signal.
  Emit all affected signal groups (e.g. `graphSeriesChanged` and `stationChanged`) together.
- **Put QSettings inside the Sailjail-whitelisted config path and sync explicitly.**
  Default `QSettings` path (`~/.config/<org>/<app>.conf`) sits outside the app's whitelisted
  config directory, so writes silently fail and station/settings do not survive restart.
  Construct `QSettings` with an explicit file inside `QStandardPaths::AppConfigLocation`
  (e.g. `settings.ini`) and call `sync()` after persisting user choices/settings.
- **Device-test real UI flows, not only host tests:** verify fresh install/default URL,
  connection test, picker search/station selection, live dashboard + graph period switches,
  restart persistence, offline cached fallback, and legacy UUID resolved/unresolved migration
  on the target device; host tests cannot catch QML binding/sandbox persistence issues.

## From plan reviews — `add-map-landing-page` (Opus 5.5 / Kimi K2.7)

- **Verify live API contracts and version claims before trusting review output.** Run
  `/healthz`, inspect `Content-Encoding`/response body, and check source commit history instead
  of inferring a deployed version from missing fields: the live service reported v0.3.0 with
  gzip (~84.5 KB wire / ~398 KB decoded), yet omitted `datum` because that field was added in a
  later commit after the version bump. Re-check live fields before acting on review findings.
- **Give independent request streams their own generation/loading state.** Reusing a shared
  request counter or leaving a loading guard set across a client swap drops in-flight results or
  blocks the new fetch; use a dedicated map generation counter, reset loading on client swap, and
  restart the fetch for the new client.
- **Scoped endpoint failures must not toggle global configuration state.** A missing
  `/map/overview` route on an older/custom server is not a wrong API URL for the rest of the app;
  keep it in the screen's error/fallback state and show a scoped notice + catalog fallback instead
  of setting global `needsConfig` and creating a Settings-banner loop.
- **Removing user-visible behavior is cross-spec work.** Removing demo-data launch behavior
  changes `water-level-dashboard`, `station-catalog`, and `app-configuration` scenarios as well as
  code; scan every capability spec for contradictions and patch via MODIFIED deltas (base specs
  change only at archive), and delete the helpers/labels so the old path is unreachable.
- **Make list/flag contracts unambiguous before coding.** A `QVariantList` cannot carry a top-level
  `hasOverviewData` flag; document a plain station list plus a separate top-level boolean property,
  and copy the list once into an id lookup in QML instead of binding repeated property reads.
- **Every network feature must include timeout and graceful-failure behavior in specs and tasks.**
  Use the client's bounded connect/global timeouts, clear loading on failure, keep cached or
  fallback data and expose retry, and never hang or cache partial responses.
- **Decide map gesture vs PullDownMenu ownership early.** Silica `PullDownMenu` requires a flickable
  and will conflict with vertical map pans; specify which chrome owns pull-down and which area
  consumes map drag/pinch, then verify on the device.
- **Validate assets with the right offline tool.** JSON map data can be checked with
  `python3 -m json.tool`; `node --check` rejects QML JS files with `.pragma library`/`.import`.

## From implementation — `add-map-landing-page`

- **Cast 64-bit FFI integers to `qlonglong` before forming a `QVariant`.** Qt 5 has no
  `QVariant(int64_t)` overload and aarch64 `int64_t` is `long`, so inserting raw
  `i64` fields (timestamps/counters) into a `QVariantMap` is ambiguous; cast explicitly
  and verify with the cross/SDK build rather than host-only checks.
- **QML data/assets can fail only at runtime, not in C++ compile.** Keep QML asset loads
  (for example local JSON via `XMLHttpRequest`) and gesture wiring in the device checklist;
  the Sailfish build passing does not validate QML property bindings or at-runtime parse errors.

## From PR review — `add-map-landing-page` PR #6 (OCR + Kimi K2.7)

- **Reset all server-scoped state on API-base/client swap.** Clear/reload the cached station
  catalog and overview, invalidate in-flight catalog/map generation counters, and immediately
  restore local bundled station fallback so the map is not empty or showing the old server's
  stations while the new client loads.
- **Map app-resume refresh needs an explicit app-active hook.** A root QML page can remain
  `PageStatus.Active` while the app is backgrounded, so `PageStatus.Active` alone never re-runs
  the 1-hour freshness check on resume; connect `Qt.application.stateChanged` as well.
- **Join OSM relation member ways before simplifying river geometry.** Simplifying individual
  ways produces thousands of tiny/zero-length segments and inflates the bundled asset; merge
  shared endpoints first and drop rounded degenerate lines.
- **Keep localized status wording neutral across contexts.** A label reused for reference-level
  and 90-day-range states should avoid flood/low-water terms; use consistent participles
  (`Fallend`) and neutral labels (`Nahe Tiefststand`/`Nahe Höchststand`).
- **Pin external map-data sources and record generation metadata.** Use immutable Natural Earth
  tags/commits, read inputs explicitly as UTF-8, and record a `generated_at` date in the bundled
  JSON for traceability.

## From implementation, OCR review, and device testing — `add-gps-nearest-stations`

- **Avoid forward references to later sibling ids in QML visibility bindings.** Binding an
  earlier panel's `visible` to a later sibling's `visible` left the map bottom overlay permanently
  hidden even though the controller state was correct; bind both panels to page-level state
  instead (and verify the overlay on device because the QML build does not catch this).
- **Sailjail permission changes need a real relaunch/profile check.** Upgrading a manifest with
  `Location` can leave an existing process on the old sandbox profile, and a fresh launch can
  wait on the OS permission prompt until the user responds. Verify grant, deny, and revoke by
  relaunching the app after changing permissions; a revoked `Location` grant should surface the
  in-app Permission/Settings/Retry guidance without crashing.
- **GeoClue may return a recent hint and report refinement ended quickly.** On Sailfish, a
  `requestUpdate` can produce a recent last-known hint and provider timeout/refusal well before
  the app deadline, while a Retry can deliver a fresh fix with accuracy. Keep the hint results
  visible, label them honestly, keep Retry available, and do not promise fresh refinement until
  it is observed on device.
- **Do not treat missing `positionUpdated` timestamps as fresh by default.** Freshness must come
  from a valid fix timestamp within the request-start window; ignore invalid timestamp updates
  and let the deadline/Retry path handle them.
- **Keep provider/permission logging coordinate-free.** The Qt GeoClue backend logs client paths
  and setup errors, but never pass `QGeoPositionInfo` or coordinates to app logging; verify both
  QSettings and the in-app debug log after a fix.

## From PR review — `add-gps-nearest-stations` PR #9 (Gemini 4 Neon)

- **Owner-scoped pending state must be cleared and guarded on every terminal path.** A shared
  pending fix/recent-hint coordinate pair can leak across owners or republish after cancel/error
  when only the metadata flag is cleared. Clear pending coordinates on cancel, clear, error,
  reset, and resolution; initialize unset coordinates with `NaN` (never `-1.0`, which is a valid
  geographic coordinate); guard late hint resolution with the active/busy owner state.
- **Every completion source for pending metadata must wake settlement.** If a fix waits for
  metadata and the map-overview request or bundled loader settles first, call the pending
  resolver from that completion path; catalog failure must settle even if an exception message
  is empty. Also treat an in-flight catalog refresh as pending even when a cached station list
  already exists, or a fix with no usable cached coordinates reports catalog-unavailable early.
- **Gate empty-query GPS placeholders on the trimmed query being empty, not merely short.**
  A one-character manual query hides the GPS status/error panel, so suppressing the picker
  placeholder for short queries leaves a blank screen when recents are empty.
- **Clear GPU/controller state before a new map lookup and keep picker panels subordinate to
  manual search.** A new map GPS request should close any preview card and reset the
  last-centered key (so identical recent coordinates still re-center); a client swap should
  close GPS-sourced fallback previews. In the picker, hide GPS status/accuracy panels when the
  user is typing a manual query, make Retry clear the query, and keep `ViewPlaceholder` gating
  aligned with the trimmed query.
- **Unset off-map/overlay states need explicit touch/visibility handling on device.** Add
  pointer-absorbing backgrounds to map overlay panels so taps in padding/labels do not fall
  through to map pan gestures, and highlight the map GPS button while a lookup is busy.

## From implementation — `add-favorite-stations`

- **Run the build/lupdate before finalizing `.ts` files.** `lupdate` can reorder contexts and
  fill duplicate-source translations via its same-text heuristic while marking them
  `type="unfinished"`; after a build, grep the German catalog for `unfinished` and clear any
  markers on non-empty translations before committing, or `lrelease -nounfinished` will skip
  those strings. Verify the clean-tree build leaves `.ts` files unchanged.


## From device verification — `add-favorite-stations`

- **Treat provider `QGeoPositionInfoSource::updateTimeout` as advisory, not the app deadline.** Sailfish GeoClue can emit `updateTimeout` within seconds even when `requestUpdate(15000)` was requested; wiring it straight to the terminal timeout handler aborted lookups before the app-owned 15 s deadline and made Retry look ineffective. Keep the app timer authoritative, ignore early provider timeouts, and show an inline `BusyIndicator` with the locating/refining text and Cancel until the app deadline or a fix arrives. Because the Qt5 GeoClue source ignores `requestUpdate()` while its own request timer is active, re-requesting on the same source does not help; after a cold-start deadline expiry, retry once with a fresh `QGeoPositionInfoSource` while preserving any published hint/results.
- **A stale/duplicate one-shot geolocation reply still consumes the provider request.** GeoClue stops its request timer when it delivers any position, even one rejected as an old/duplicate hint; schedule the remaining-budget re-request for valid stale replies too.
- **Anchor freshness to the user request, not internal retries.** Keep a separate attempt clock for provider retry/deadline budgeting; resetting the request-start timestamp on retry misclassifies a fix measured during the first attempt and delivered during the second as a hint.
- **A `PullDownMenu` inside a short chrome `Flickable` needs a full-height hit area only after the drag finishes.** Menu items rendered below the flickable height were visible but received no touch events (taps fell through to the map). Expand the flickable height while the menu is active, but gate it on `!flickable.dragging` so height changes do not disturb the pull-down gesture; verify all menu entries from the map page on device.


## From PR reviews — `add-favorite-stations` PR #15 (Gemini Helium + GPT Sol)

- **A hit-area-only overlay must not change the underlying map's layout.** Expanding a chrome `Flickable` over the map to make pull-down menu items tappable collapsed `MapView` when it was anchored to `chromeFlickable.bottom`, resetting the viewport via `clampHeight`. Anchor the map to a stable chrome height and only raise/expand the menu overlay's hit area/z-order; verify pan/zoom survival and Nearest-to-map-center with the menu open.
- **Reject empty catalogs before writing cache and scope catalog caches by normalized API base.** Writing `stations.json` before rejecting `[]` destroys the last offline catalog/legacy mapping; an unscoped catalog cache can let a previous server overwrite or destructively migrate favorites after a client swap. Use a versioned envelope with normalized `api_base` (like the overview cache), fail closed on empty writes, and test offline reload after a rejected empty response.
- **Persisted IDs need the client's validation and canonical catalog spelling.** Case-variant slugs can match case-insensitively for availability but fail exact map lookup/API requests; malformed IDs can be stored and later fail as configuration errors. Reuse one Rust validator across persistence/FFI, canonicalize slug favorites from catalog metadata, and normalize map/QML lookup keys.
- **A provider timeout is advisory; keep acquisition bounded within the app window.** Ignoring early `updateTimeout` alone can leave a spinner running after GeoClue stops a one-shot request or returns a stale hint; re-request the remaining time within the original deadline and stop on first fresh fix/cancel/expiry. Also gate UI actions like Locate on availability, not just coordinates.

## From implementation and device verification — `add-station-gauge-context`

- **Canvas/Qt Quick label collision must preserve visual order around a fixed priority label.** A greedy gauge-label placement that allows secondary labels to cross the fixed current-level marker or cascades collisions upward can visibly attach a label to the wrong marker and drop the topmost reference. Merge coincident reference values into one label, keep label order non-crossing around the current marker, bound nudges with explicit leader lines, and skip only when no nearby slot fits; verify dense/clustered real data on device because the Sailfish build does not validate QML placement.

## From PR review — `add-station-gauge-context` PR #20 (GPT-6 Sol)

- **Scope every server-derived cache by normalized API base, including per-station summaries.** A stale station summary from a previous API server can otherwise load immediately after a base swap and remain visible if the new fetch fails; scope reads/writes by normalized base and deliberately ignore unscoped legacy entries.
- **On a successful client/base swap, invalidate in-flight station requests and compare the normalized base.** Reset loading/generation before starting the new fetch so an old server's late completion cannot repopulate or persist station data; testing the same normalized base must not clear gauge/dashboard context.
- **Unit-filter every derived comparison, not only shared scales.** Hero/delta-vs-MW math must ignore a characteristic whose unit differs from the summary unit instead of comparing raw numbers.
- **Unknown shorthand names must not inherit recognized-group semantics.** Only recognized depth marks (`TuGLW`/`TuRNW`) get depth notes/grouping; unknown `Tu*`/`M_*` names use API longname/shortname fallback and the generic group.
- **Apply the same collision policy to chart captions as to gauge labels.** Keep all threshold lines, but nudge or omit colliding captions deterministically so nearby thresholds stay readable without hiding data.

## From OCR review — `add-station-gauge-context` PR #20

- **Reuse the serialized/raw model type for validation-sensitive conversions.** A separate cache struct duplicating nullable/default and finite-entry validation slowly drifts from live API parsing; convert through the same raw type/helper so cache and network paths enforce identical invariants.
- **Smoke tests must use the same slice/range contract as production.** Passing hard-coded series bounds with full history can pass or fail with the day's live data and no longer exercises the production call path; derive bounds from the same sliced observations.
- **Avoid redundant reset helpers that emit mixed server state.** When a client swap already clears display values and emits all NOTIFY groups, calling an additional reset helper that recomputes old history and emits partial signals creates transient mixed state; clear via one path with complete signals.

## From plan review — `add-station-navigation` PR #33 (GPT-6.2 Sol)

- **Separate merged API work from deployed/data-ready live acceptance.** A feature can be merged in the sibling API while the public server still omits the new fields or has not run the required catalog/graph sync; name an explicit feature-enabled test base with known interior and endpoint fixtures, and never treat disabled/empty live values as a passing acceptance test. Cover wire behavior with deterministic fixture tests before live/device checks.
- **“Return to the map” must be specified against every stack origin.** A pushed dashboard can sit above Favorites, a picker, Settings, or another page, and a missing-station signal may fire while the dashboard is inactive. Define how the app returns to the root map without changing ordinary Back behavior, and verify each origin.
- **Reconcile cached and fetched selection metadata in both directions.** A cache-first hop can fill the dashboard while leaving saved/recent labels blank if metadata was unknown when selected; fill missing saved/recent fields from the matching base-scoped cache, then overwrite with canonical fetched metadata on a successful refresh, and test cache-only restart persistence.
- **Share wire/cache validation and define canonical ID spelling.** Normalize/validate optional IDs through one raw/helper path on both network and cache reads, reject self-links case-insensitively, and use catalog/map canonical spelling plus case-insensitive recent dedupe so mixed-case IDs cannot cause duplicate recents, false 404s, or no-op buttons.
- **Specify when cached links become actionable and guard stale targets.** Loading guards need an explicit transition after cache-first refresh success/failure/timeout; controller actions should reject loading/legacy-pending calls and targets no longer matching current links, with generation counters protecting against superseded completions.
- **Order translation and validation steps around build side effects.** Run `lupdate` before finalizing German catalogs, verify zero `unfinished` markers and a final clean-tree build that leaves `.ts` files unchanged; separate live smoke from offline checks; validate the named change before archiving and the resulting capability specs after archiving.

## From implementation and device verification — `add-station-navigation`

- **Verify Sailfish theme icons on the device, not only in SDK QML references.** The Sailfish 5.1 device theme ships both `icon-m-left` and `icon-m-right` even though Silica QML only references the right arrow; prefer the actual symmetric icon (for example `icon-m-left`) instead of rotating an icon, and check the target theme assets or render on device before adding rotation/fallback workarounds.
- **After installing an RPM over a running app, stop and relaunch the process before testing.** `invoker --single-instance` can activate the old process/QML still in memory, so screenshots/logs show stale UI even though the package upgraded; kill the existing app process, relaunch, and verify the new installed binary/QML timestamp or version.
- **Block the API host for offline device tests instead of turning off Wi-Fi.** Add a temporary root `/etc/hosts` entry mapping the API host to `127.0.0.1` (restore afterward) so requests fail quickly while SSH stays available; this lets cached-summary/offline flows be driven and screenshotted on the device.

## From implementation review — `add-station-navigation` PR #34 (GPT-6.2 Sol)

- **Only authoritative metadata may correct a wire ID's spelling.** Recents/favorites are user-derived hints and can hold stale or wrong-case IDs; use them for display labels only, keep the API-supplied neighbor ID unless catalog/map metadata matches, and add a regression case where a wrong-case hint must not cause a false 404 or cache miss.
- **Put empty/missing prompts on the page the user lands on.** Popping a dashboard back to the map requires the map page itself to show the pick-station/missing-station prompt instead of relying on the popped dashboard's banner.
- **Icon-only Qt Quick controls need real button accessibility, not just a name.** Set `Accessible.role: Accessible.Button` and handle `Accessible.onPressAction` (same guarded action as click) because Silica `IconButton` is a mouse area without an accessible press handler by itself.
- **Split verification checkboxes to match what was actually exercised.** Live cache round-trip smoke is not a deterministic fixture, and a device check of one origin does not cover Favorites/covered-dashboard stacks; add deterministic fixture/endpoint checks and leave unexercised acceptance paths explicitly unchecked.

## From PR review and device verification — `add-cover-background-refresh` PR #38 (GPT-6.2 Sol)

- **Keep the existing live client when a connection test succeeds for the same normalized API base.** Replacing the holder with the temporary probe makes in-flight worker completions fail the client-holder check without clearing loading or emitting completion, which strands refresh and wake-lock ownership. Swap clients only on initial setup or a normalized-base change.
- **Commit outcome state before clearing loading.** A station-not-found completion must clear selection/display via a state-only helper before emitting `loadingChanged`/`refreshFinished`; do not call a cancellation helper that emits loading completion while the old selection is still visible.
- **Native KeepAlive enable/disable updates are deferred through a zero-delay timer.** Retain wake-token ownership across brief ineligibility until the request completes, and finish a still-running unowned `BackgroundJob` from `onEnabledChanged` (where `enabled` is already true) rather than an earlier eligibility handler that may still see the old disabled binding; otherwise a rapid disable/re-enable can leave suspend prevention running forever.
- **Reject non-canonical IDs at validation, not just for comparison.** Trimming only while comparing accepts `" id "` and later forwards a malformed ID to requests/cache keys; reject surrounding whitespace or normalize before adoption.
- **Do not read a bound property inside a QML handler for the same transition.** `coverRefreshEligible` can still hold the old status during `onStatusChanged`; call a direct predicate that reads the current `status`/eligibility so activation handlers cannot miss a transition.
- **Document scheduler slots separately from fetch/retry cadence.** A `BackgroundJob` slot may skip when data is fresh, and configuration errors disable the job; describe nominal scheduled slots plus stale-activation/manual requests and retry preconditions instead of promising a request every interval.
- **Distinguish unit cache guards from controller lifecycle coverage.** A Rust stale-token check only covers direct commit calls; stale-worker discard and wake release must be verified in the controller seam or on-device logs.

## From plan review — `add-river-view` PR #39 (GPT-6.2 Sol)

- **Cache keys must match the server's entity-resolution semantics exactly.** If an API prefers exact spelling before case/Unicode folding, do not fold cache keys: store by normalized API base plus the exact trimmed request and retain the canonical echoed name separately, or case-distinct names can return another river or evict another server's cache.
- **Judge async completion validity by request identity/version, not captured client-holder identity.** A same-base connection probe may replace the client pointer while preserving the endpoint; guard with generation, requested key, and captured normalized base (keeping the holder alive for the worker) so valid in-flight results still clear loading/apply/commit.
- **A controller-global resource key is not enough for a stackable page.** Pages can remain below dashboards/pickers; each page must own its requested key and restore/revalidate it on activation, including nested Back and base-swap-while-covered cases. App-wide foreground/resume events must be handled only by the active/current page; covered pages must ignore them so hidden pages cannot restore over the visible page's state.
- **Classify API error envelopes by exact entity prefix, not substring anywhere.** Server messages may echo user input containing keywords like `route not found`; parse exact prefix/entity forms and test overlapping text. Keep feature-scoped errors local: a route-not-found on an optional endpoint must not set global config flags or clear selection.
- **Validate the response against the requested contract before publish/cache.** Check echoed entity/period/unit and row invariants (active flags, matching river) so malformed or wrong-contract HTTP 200 payloads cannot poison cache; validate the echo against the request under the API's own resolution equivalence (not just internal row consistency) and require IDs/fields the UI needs to act (for example a non-empty valid station ID) so cached rows cannot become dead actions; verify failed/invalid refresh leaves previous cache intact.
- **Verification tasks must name the layer that owns the behavior.** Rust fetch/store tests cannot prove C++ discards stale completions or QML controls are operable; add a controller seam or controlled delayed-response check plus device checks for refresh button states, both themes, and actual assistive activation (or record the OS limitation honestly).


## From PR reviews — `add-water-search` PR #47 and `skip-negative-km-river-stations` PR #48 (GPT-6.2 Sol)

- **Cache-first catalog adoption after a base swap must run the same migration/resume path as network success.**
  Loading a fresh catalog cache on return from an empty base-reset path can otherwise skip legacy
  saved-station/recents/favorites migration and selection resume; keep cached data distinct from
  network-authoritative catalog state. If the adopted cache is stale, allow positive legacy-ID
  matches but keep missing legacy selections/recents/favorites pending until a successful
  complete refresh resolves or drops them. Persist positive UUID-to-slug rewrites while
  retaining unmatched legacy entries, otherwise UI actions by resolved slug (favorite removal,
  recent-history dedupe) no longer match the stored legacy record.
- **Split catalog fetch from cache commit across FFI/controller boundaries.** A valid completion
  from an older base must be discarded by generation/base checks before it can overwrite the single
  base-scoped catalog cache; otherwise a later offline restart on the new base gets a cache miss.
- **Expose catalog refresh in-flight state separately from catalog usability.** With cached results
  plus a stale-error notice, Retry must show busy/disabled feedback while the request runs instead of
  staying enabled and silently hitting the in-flight guard.
- **Derive query mode and matching threshold from the same Rust operation as results.** Qt JS and
  Rust trim different Unicode characters (for example U+FEFF BOM), so QML-side character counting can
  disagree with Rust filtering.
- **Filter invalid API rows by the complete invalid-record criterion, not one field.** Negative river
  kilometers alone would remove valid gauges (LAHN has fresh readings at negative km); pair negative
  km with missing metric and preserve gauges with a reading. Update empty-state wording/counts/spec
  for filtered-empty rivers (OHRE) and assert store filtering directly on serialized cache rows.

## From implementation — `add-water-search`

- **The SailfishOS 5.1 Qt target is Qt 5.6.3, older than much host Qt tooling.**
  Do not introduce APIs newer than Qt 5.6 (for example `QRandomGenerator` is
  5.10+ and fails the SDK build's `-I.../QtCore` header lookup). Prefer existing
  project patterns or standard C++ (`std::random_device` plus a timestamp for
  per-page seeds); verify C++ API availability with the SDK build, not host
  tools.

## From plan review — `add-water-search` PR #46 (GPT-6.2 Sol)

- **Keep local typing/search filtering separate from catalog loading.** A search page that triggers a catalog fetch from a text-change handler can retry on every keystroke; load on page open/explicit Reload only, and treat empty and 1-character queries as local suggestion state consistently in design, specs, and tasks.
- **Do not build a feature's lifecycle on unrelated shared loading/error signals.** Catalog readiness/loading/error signals may omit failures, be cleared by another feature, emit readiness only on success, or not fire on base reset; expose a dedicated settled-outcome state/signal with generation/base snapshot and page-local errors, including invalidation when a covered page returns after a base change.
- **Resolve favorite-derived suggestions by station ID against the current catalog.** Use the matched catalog row's exact water spelling, preserve favorite order, skip absent favorites, and dedupe repeated exact names without folding genuinely distinct spellings; define a per-page suggestion seed so clearing/Back does not reroll while the page is unchanged.
- **Scope "no requests" claims around existing background behavior.** A feature that reuses the station catalog cannot prevent existing catalog-completion legacy migration refreshes; specify that the feature itself does not initiate per-station requests for its rows.
- **Verify accessibility activation, not only labels.** Result rows need the same guarded action for touch and `Accessible.onPressAction`, with focus retention checks on device or an explicit OS limitation note.
- **Match wording to the actual matching algorithm.** Unicode case folding handles `STRASSE` ↔ `Straße`, not accent folding (`mul` ≠ `Mül`); translate UI headings/labels while keeping data names verbatim.

## From implementation — issue #26 summary datum qualifier

- **Carry a display qualifier through every surface that shows the value, not only the first endpoint that exposed it.** The map overview carried `datum` while the summary model, cache, FFI, controller, dashboard, and cover did not, so Normalnull values looked different across screens. Add the field to one shared pipeline (model/domain/cache/FFI/controller) with absent/null/recognized variants tested and reuse the same display rule on every surface.
