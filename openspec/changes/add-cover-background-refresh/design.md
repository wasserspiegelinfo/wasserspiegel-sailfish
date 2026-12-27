# Design

## Context

`qml/cover/CoverPage.qml` is a `CoverBackground` bound to `AppController` (`hasStation`, station name/water, `currentLevel`, `change1Day`, `fromCache`) with a `CoverAction` sync button calling `appController.refresh()`. `AppController::refresh()` runs the blocking Rust `fetch_station()` on `QtConcurrent`, has bounded client timeouts, updates dashboard/cover state via `populateFromMetrics()`, and preserves displayed data on failure while falling back to cache if no data was yet shown. `m_lastUpdatedMs` is the payload fetch timestamp (`fetched_at_ms`) and `fromCache` indicates cached display.

Sailfish OS 5.1 provides the Harbour-allowed `Nemo.KeepAlive 1.2` QML module (`libkeepalive` package) with `BackgroundJob`: system-aligned wakeup frequencies including `BackgroundJob.FifteenMinutes`, `enabled` lifecycle (false stops timer and ends suspend prevention), `triggered`, `begin()`, and `finished()`. The Silica `Cover`/`CoverBackground` status property exposes `Cover.Active` while the cover is visible and interactive on the Home screen; a peek can show an inactive cover. Covers that run timers must scope work to that status. `refresh()` currently returns `void`, has no completion/token, and writes the Rust cache inside the worker before C++ can reject a superseded result.

## Goals / Non-Goals

**Goals:**
- Refresh the active cover's selected station every 15-minute system-aligned slot via a true Sailfish BackgroundJob while the cover is active.
- Refresh immediately on a stale cover activation (missing/invalid timestamp or age at least 15 minutes), without duplicate requests or retry storms.
- Own each refresh/wakeup by token/generation so completion, cancellation, disable/re-enable, manual sync, and supersession cannot leak wake locks, double-finish, or commit stale state/cache.
- Prevent superseded responses from overwriting newer cache entries; validate minimum summary completeness before publishing/caching.
- Preserve last reading/cache/offline label on failures; keep existing station-not-found/manual sync behavior.
- Keep freshness-due logic host-testable in Rust, package `libkeepalive` compatibly, and document battery/network behavior.

**Non-Goals:**
- Wakeups/refresh when cover is inactive (exact target behavior for peek/lock/screen blanking must be verified on device and added as an extra gate if `Cover.Active` alone is insufficient).
- Background map/catalog/GPS/notification work, configurable interval UI, refresh-age text, battery-saver integration, widget/lockscreen changes, landscape orientation.
- Backend/API changes or cache format changes (except validation/stale-write protection).

## Decisions

### Scheduling and eligibility in CoverPage QML

Import `Nemo.KeepAlive 1.2` in `qml/cover/CoverPage.qml` and add one `BackgroundJob` at `frequency: BackgroundJob.FifteenMinutes` with `triggeredOnEnable: false`. Its `enabled` binding requires `cover.status === Cover.Active`, `appController.hasStation`, `appController.configured`, `!appController.needsConfig`, and `!appController.legacySelectionPending`. `enabled` is the single lifecycle gate: disabling stops the native timer and ends suspend prevention. Device verification must check what the target reports for foreground, Home-screen active, peek, lock, and screen blanking; if the target keeps `Cover.Active` true in a state where wakeups are not wanted (for example locked/blanked), add that platform state as an explicit additional gate rather than relying on `Cover.Active` alone. `BackgroundJob` enable/disable updates are native-deferred, so the trigger handler re-checks the same eligibility predicate synchronously before starting work rather than assuming `enabled` state is fresh.

`onTriggered` is the only path using the native wakeup ownership:
1. Re-check eligibility and freshness (`coverRefreshDue()`); if not eligible/not due, call `finished()` immediately and start no request.
2. Otherwise call `appController.refresh()` to obtain a new refresh token (0 when skipped because loading/no station/etc.). If 0, call `finished()` immediately.
3. If a token is obtained, store it as the cover's owned wake token. `onRefreshFinished(token, ok)` clears the owned token and calls `finished()` only when the token matches the owned wake token; a mismatched/superseded token is ignored for wake ownership. Because `BackgroundJob` applies enable/disable through a deferred native timer, the cover retains token ownership across brief ineligibility until completion; if the job is still native-running without a token on re-enable, the cover finishes that orphaned wake. A completion while disabled does not call `finished()` for a disabled/re-enabled job; disabling the job itself releases suspend prevention.

Stale activation refreshes call `appController.refresh()` directly rather than `BackgroundJob.begin()` (which would emit `triggered()`); they do not acquire/own a wake token or call `finished()`. If a slot fires while that activation request is loading, `refresh()` returns 0 and the slot finishes immediately. `finished()` reschedules the next slot while enabled. The manual `CoverAction` sync remains `appController.refresh()` ignoring its token; a wakeup during a manual refresh gets 0 and finishes immediately.

### Request-token refresh lifecycle in AppController

Change `Q_INVOKABLE void refresh()` to `Q_INVOKABLE quint64 refresh()` (0 = skipped: no station/client, legacy pending, or already loading; nonzero monotonically increasing token when a worker fetch starts). Add signal `refreshFinished(quint64 token, bool ok)` emitted exactly once for the matching active request and only after its outcome/state is fully committed:

- Commit order in the completion path: verify token matches active generation and selected station/client snapshot; apply state (`populateFromMetrics` or missing-station clearing or error/cache fallback), perform validated cache commit, then clear `m_loading`, emit `loadingChanged`, and finally emit `refreshFinished(token, ok)` as the last step. Do not clear loading before applying the result.
- Cancellation/supersession paths (`selectStation`, `clearSelectionForMissing`, API base/client swap, legacy transitions) invalidate the active token/generation, clear loading, and emit `refreshFinished(oldToken, false)` once for the invalidated request; subsequent late completions see a token mismatch and perform no UI/cache mutation or signal.
- Skipped `refresh()` calls emit no `refreshFinished`; callers (the cover job) call `finished()` immediately for token 0.
- Existing same-normalized-base connection-test behavior preserves the current station/in-flight same-base fetch; no false token cancellation there.
- No new network semantics: one summary request with existing bounded timeouts/error mapping. A best-effort cache write failure logs without invalidating a successful live result.

### Cache commit and minimum summary validation

Move cache persistence out of the Rust worker fetch so a superseded response cannot overwrite a newer cache entry. Split the Rust/FFI path into a pure fetch (returns metrics without caching) and an explicit cache commit called by `AppController` on the main thread only after token/generation/selection/client-base revalidation and before emitting completion. The commit uses the snapshot's normalized API base; reversed completion order (server A late after server B/new selection) discards A before cache write, and same-base valid requests still commit normally. Update Rust live smoke/bridge tests to call the explicit commit path. Add a deterministic reversed-completion-order test at the cache/commit seam (or documented fake-worker seam) proving a discarded response never writes cache, plus verify same-base completion still commits.

Before publishing/caching a fetched summary, validate minimum completeness rather than accepting all-defaulted responses:
- response must contain an explicit `water_level` object (not defaulted from a missing field);
- `station.id` and `water_level.station_id` must be non-empty and match the requested station ID case-insensitively;
- `water_level.unit` must be non-empty;
- `latest: null`, empty/omitted trends/observations, missing/empty `characteristic_values`/`navigation_state`, optional location fields, and optional navigation links remain valid (existing behavior preserved).

Invalid/partial HTTP-200 payloads map to a parse/invalid-response error (existing stable error category) and take the normal failure path: keep last displayed/cache data, do not publish, do not write cache. Add Rust unit/fixture tests for missing `water_level`, mismatched `station.id`/`water_level.station_id`, empty unit, and valid `latest: null`/optional-field payloads.

### Freshness check and Rust seam

Add `Q_INVOKABLE bool coverRefreshDue() const` on `AppController` using `m_lastUpdatedMs`, `QDateTime::currentMSecsSinceEpoch()`, and `kCoverRefreshIntervalMs = 15 * 60 * 1000`. Implement the arithmetic in pure Rust `cover_refresh_due(last_refresh_ms, now_ms, interval_ms) -> bool` exposed via cxx:

- due when `last_refresh_ms <= 0` (missing/invalid timestamp), when `now_ms < last_refresh_ms` (negative age / future fetch timestamp), or when non-negative age is at least `interval_ms` ("at least 15 minutes throughout");
- not due when non-negative age is less than `interval_ms`;
- non-positive `interval_ms` returns `false` deterministically (never due; avoids refresh loops if misconfigured);
- use overflow-safe signed comparison/subtraction (saturating arithmetic; no `now - last` overflow).

Add Rust unit tests for missing/invalid timestamp, just-inside/at/after interval boundaries, future timestamp/negative age, non-positive/huge intervals, and unchanged valid fresh case.

### Cover activation, scheduling, and failure semantics

When cover status transitions to `Cover.Active`, call `appController.refresh()` directly if `coverRefreshDue()` and not loading (not `BackgroundJob.begin()`); this is an explicit exception to "retry only next scheduled slot": after a failed/missing refresh, reactivating the cover while data remains stale/missing attempts again. Scheduled slots also run the same freshness check: a slot immediately following a fresh activation refresh finishes without fetching; a slot after a failed activation refresh (still stale) retries. The nominal scheduled cadence is one system-aligned slot per 15 minutes (~96 slots/day); activation refreshes are extra user-triggered background transitions and may add requests, so documentation says ~96 scheduled slots/day nominal, not a hard cap on all automatic/manual requests. Because BackgroundJob wakeups are system-aligned, the first wakeup may occur earlier than 15 minutes.

On failure/timeout/rate-limit/server/parse/invalid response, keep last reading/cache and cover rendering, no immediate retry loop; retry at next slot or a later stale cover activation. Existing `fromCache` rule unchanged: offline label shown only when displayed payload came from cache; a previously live reading remains shown without being newly relabeled offline after a failure. Genuine station-not-found keeps existing selection clearing, cover placeholder, and disables background work. Route-not-found/configuration errors, timeouts, and rate limits preserve the selection/data rather than clearing.

### Packaging, docs, and version

Add `Requires: libkeepalive` to `rpm/wasserspiegel.spec`; verify Harbour/`sfdk check` accepts `Nemo.KeepAlive 1.2` and package dependency without new permissions. Update `README.md`: cover section and roadmap (remove "Background cover refresh"), document 15-minute system-aligned BackgroundJob cadence while cover active only, ~96 scheduled summary requests/day nominal (plus manual/stale activation refreshes), paused states, reactivation retry exception, retained reading on failure and existing offline-label rule, manual sync unchanged, and no new permissions. Bump About changelog/version to `0.9.0` and RPM `Version: 0.9`/changelog with real German changelog translations; verify a clean build/`lupdate` leaves both translation catalogs unchanged and zero `unfinished` in the German catalog.

## Risks / Trade-offs

- **Battery/network impact of 15-minute wakeups (~96 scheduled requests/day while cover active)** -> Scope strictly to active cover + configured selected station; skip when not due/loading; one summary request per slot; document nominal cadence vs activation/manual extras; verify device behavior.
- **BackgroundJob deferred enable/disable or wake lock stuck on supersession** -> Request tokens/generations, synchronous eligibility re-check in `onTriggered`, owned wake token matched in `onRefreshFinished`, immediate `finished()` for skipped wakeups, cancellation emits completion once; verify disable/re-enable, manual sync, supersession, station-not-found on device.
- **Stale cache write after supersession/client swap** -> Split fetch and cache commit; commit only after token/base/selection validation on main thread; deterministic reversed-completion test; best-effort cache failure does not invalidate live data.
- **Partial HTTP-200 payload overwriting complete data** -> Explicit minimum summary validation before publishing/caching; valid `latest: null`/optional fields still accepted; fixture tests.
- **Target `Cover.Active` may cover peek/lock/blank states unexpectedly** -> Verify target status matrix on device; add explicit additional platform gate if needed rather than claiming unsupported wakeup guarantees.
- **Clock skew/missing timestamp/invalid interval** -> Rust helper with saturating arithmetic, non-positive interval false, future timestamp due; unit tests.
- **QML KeepAlive runtime behavior cannot be validated by C++ compile** -> Device verification of import, foreground/Home/peek/lock/blank transitions, two native 15-minute slots on shipped RPM with timestamped evidence, manual sync, failure/offline, station-not-found from open/covered dashboard, and no stale wake locks.
- **Rollback** -> Additive QML/controller/signal/FFI/cache-commit/package/docs; cache/settings formats unchanged; removing feature leaves prior behavior.
