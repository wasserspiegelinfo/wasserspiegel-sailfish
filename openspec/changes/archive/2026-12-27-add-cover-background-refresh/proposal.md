# Proposal

## Why

The home-screen cover currently updates only when the app refreshes (launch/resume, dashboard refresh) or when the user taps its manual sync action. Issue #24 asks for a background/periodic cover refresh so the reading stays current without opening the app. Sailfish's Harbour-allowed `Nemo.KeepAlive 1.2` `BackgroundJob` provides the platform scheduler needed for bounded wakeups, while cover status (`Cover.Active`) keeps work scoped to when the cover is actually visible.

## What Changes

- Add a Sailfish `BackgroundJob` in the cover page using `Nemo.KeepAlive 1.2` with a 15-minute system-aligned wakeup frequency, enabled only while the cover is active, a station is selected and configured, and no legacy migration is pending. Pause/disable when the cover is inactive or the app is foreground/open; schedule no catalog, map, or GPS work.
- On cover activation, refresh immediately if the current data's fetch timestamp is 15 minutes old or missing (and not already loading); otherwise rely on the scheduled 15-minute wakeup. A successful refresh reuses the existing summary fetch/cache/populate path, updating dashboard state, persisted cache, and cover together.
- Make refresh token-owned across the C++/QML boundary: `refresh()` returns a request token (0 when skipped), `refreshFinished(token, ok)` emits once for the matching active request only after its state/cache outcome is committed, and cancellation/supersession emits completion once so `BackgroundJob.finished()` releases the wake lock; skipped/ineligible wakeups finish immediately without duplicate requests.
- Prevent superseded responses from overwriting newer cache data by splitting the Rust fetch from an explicit main-thread cache commit that runs only after token/selection/base validation; cache write failure stays best-effort and does not invalidate a live result. Validate minimum summary completeness before publishing/caching (explicit `water_level`, matching non-empty station IDs, non-empty unit) while keeping `latest: null`, empty trends/observations, and optional fields valid.
- Preserve existing failure and offline semantics: network/timeout/server/route-not-found failures keep the last displayed/cached reading and cover rendering intact, never write partial cache data, retry only at the next due slot except an explicit stale cover-reactivation retry, and keep the existing `offline` label rule (shown only when displayed data came from cache). Genuine station-not-found still clears selection using existing behavior.
- Extend the host-testable Rust seam with `cover_refresh_due(last_refresh_ms, now_ms, interval_ms)` (missing/future timestamp, at-least-15-minute boundary, clock-skew and non-positive interval handling, overflow-safe arithmetic and unit tests) used by the controller for the cover-activation and scheduled-slot freshness check.
- Package and document the behavior: declare the Harbour-allowed `libkeepalive` dependency, update README battery/network behavior (15-minute cadence, cover-active-only scope, one summary request per slot, skipped states, retained reading on failure, manual sync), update About changelog/version (`0.9.0`) and RPM version (`0.9`), and add real German changelog translations. Keep the manual cover sync action unchanged.
- **Out of scope**: Background refresh while the cover is inactive/device is locked or screen is off; map overview/catalog/GPS/notification background jobs; configurable interval UI; user-facing refresh age text; battery-saver APIs; landscape orientation (separate issue, app remains portrait-only).

## Capabilities

### New Capabilities

- `background-cover-refresh`: Bounded Sailfish BackgroundJob scheduling for the active cover, freshness-gated refresh on cover activation, refresh lifecycle/wake-lock completion, failure/offline behavior, and packaging/documentation requirements.

### Modified Capabilities

_None._ Existing cover display and dashboard/cache requirements are reused without changing their contracts.

## Impact

- **Code**: `rust/src/domain.rs` or `rust/src/lib.rs` (pure `cover_refresh_due` helper + FFI/tests); `src/appcontroller.{h,cpp}` (`refresh()` start result/completion signal, cancellation completion, `coverRefreshDue` invokable); `qml/cover/CoverPage.qml` (`Nemo.KeepAlive 1.2` `BackgroundJob`, cover-status lifecycle, stale activation refresh, manual action preserved); `rpm/wasserspiegel.spec` (`Requires: libkeepalive`, version/changelog); `qml/pages/AboutPage.qml`, `README.md`, `translations/harbour-wasserspiegel{-de,}.ts`.
- **Runtime/Network**: At most one summary `GET /api/v1/stations/{id}/summary?period=P10D` per 15-minute BackgroundJob wakeup while the cover is active; uses existing HTTPS client, bounded timeouts, cache, and error mapping; no new endpoints or API changes; no wakeups when the cover is inactive or no station is selected.
- **Users**: Home-screen cover reading refreshes automatically while the cover is shown (up to ~96 small requests/day at the 15-minute cadence) with unchanged manual sync and offline/error placeholders; README documents battery/network trade-offs.
