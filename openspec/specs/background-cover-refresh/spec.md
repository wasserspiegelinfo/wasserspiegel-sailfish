# background-cover-refresh Specification

## Purpose
Defines bounded Sailfish `Nemo.KeepAlive` background refreshes for the active home-screen cover, including 15-minute scheduling, stale activation refresh, token-owned wake-lock completion, summary validation/cache-commit safety, and failure/offline behavior that preserves the last reading.

## Requirements

### Requirement: Cover schedules 15-minute refreshes only while active

The cover SHALL use the Harbour-allowed `Nemo.KeepAlive 1.2` `BackgroundJob` at the 15-minute frequency to refresh the selected station while the cover is `Cover.Active`. The job SHALL be disabled when the cover is inactive or the app is foreground, no station is selected, configuration is invalid, or legacy selection migration is pending, and trigger handling SHALL re-check eligibility before starting work.

#### Scenario: Active cover schedules 15-minute refresh
- **WHEN** the app is minimized and its cover is active with a selected configured station
- **THEN** the BackgroundJob is enabled at `BackgroundJob.FifteenMinutes`, and a due wakeup triggers one summary refresh of that station without fetching catalog, map, or GPS data

#### Scenario: Foreground or inactive cover pauses background work
- **WHEN** the app is opened foreground or the cover status becomes inactive
- **THEN** the BackgroundJob is disabled and no further cover wakeups occur; returning to an active cover re-enables the job and refreshes immediately only if data is missing/invalid or at least 15 minutes old

#### Scenario: Target cover states are verified
- **WHEN** the app runs foreground, on an active Home-screen cover, or the cover is peeked/locked/screen-blanked on the target device
- **THEN** the actual `Cover.Active` reporting is verified; if an unwanted state still reports Active, an explicit additional platform gate prevents background work there

#### Scenario: No selected station or invalid state skips work
- **WHEN** the cover is active but no station is selected, the API configuration is invalid/needs config, or a legacy selection is pending
- **THEN** the BackgroundJob is disabled and no station summary request starts

### Requirement: Wakeups and refresh lifecycle are token-owned

Each refresh SHALL have a monotonic request token; `refresh()` SHALL return 0 when skipped and a token when started, and `refreshFinished(token, ok)` SHALL emit exactly once for the matching request after its state/cache outcome is committed. The cover SHALL own only the token of its native wakeup and call `BackgroundJob.finished()` exactly once for that matching token or immediately for skipped/ineligible wakeups.

#### Scenario: Wakeup during loading or manual refresh does not duplicate
- **WHEN** a cover wakeup fires while a refresh is already loading (including from the manual sync action)
- **THEN** `refresh()` returns 0, no second request starts, and the wakeup finishes immediately without holding the device awake

#### Scenario: Wake lock released on every outcome and supersession
- **WHEN** a background-started refresh succeeds, fails, returns station-not-found, or is superseded/canceled by selection, client/base swap, or cover disable/re-enable
- **THEN** the matching active token emits completion after state commit (or cancellation emits once), the cover finishes only its owned wake token, and no stale token leaves the device awake or finishes a newer job

#### Scenario: Stale activation uses direct refresh
- **WHEN** the cover becomes active with stale/missing data
- **THEN** the cover calls the controller refresh path directly (not `BackgroundJob.begin()`) and does not treat it as a native wakeup requiring `finished()`

#### Scenario: Completion ordering is committed before finish
- **WHEN** a refresh response arrives
- **THEN** UI/cache state is applied before loading is cleared and before `refreshFinished` is emitted, so the cover never releases the wake lock ahead of updated data

### Requirement: Cover activation refreshes stale data with the at-least-15-minute rule

The controller and cover SHALL refresh immediately when the cover becomes active if the displayed payload timestamp is missing/invalid (<=0), future (negative age), or age is at least 15 minutes, unless loading. Fresh data SHALL not trigger an extra request; scheduled wakeups SHALL apply the same due check so a slot immediately after a fresh activation skips. Freshness arithmetic SHALL live in a host-testable overflow-safe Rust helper exposed to the controller.

#### Scenario: Stale or missing data refreshes on cover activation
- **WHEN** the cover becomes active and the payload fetch timestamp is missing/invalid, older by at least 15 minutes, or in the future relative to the current clock
- **THEN** one summary refresh starts immediately if no refresh is already in flight

#### Scenario: Fresh data waits for the scheduled slot
- **WHEN** the cover becomes active and the payload fetch timestamp has age less than 15 minutes
- **THEN** no immediate refresh starts and the next due BackgroundJob wakeup handles the next refresh

#### Scenario: Scheduled slot after fresh activation skips
- **WHEN** a native slot fires immediately after a successful activation refresh
- **THEN** the freshness check sees age less than 15 minutes and the slot finishes without a duplicate request

#### Scenario: Boundary, overflow, and clock-skew helper behavior
- **WHEN** the Rust freshness helper is evaluated with missing/invalid timestamps, ages just inside/at/after the 15-minute interval, future timestamp/negative age, or non-positive/huge intervals
- **THEN** only missing/invalid, negative-age, or at-least-interval cases report due for positive intervals, non-positive intervals return false deterministically, and arithmetic is overflow-safe

### Requirement: Background refresh failure preserves the last reading and cache

A background refresh failure (network, timeout, rate limit, server, parse, invalid/partial response, or route-not-found) SHALL keep the last displayed reading and cached data intact without breaking cover rendering, SHALL NOT overwrite cache with partial/invalid data, and SHALL NOT clear selection for route-not-found/configuration errors. Genuine station-not-found SHALL retain existing selection-clearing behavior and cover placeholder.

#### Scenario: Failed background refresh keeps last cover reading
- **WHEN** a scheduled cover refresh fails with a network/timeout/server/rate-limit/parse/route-not-found error while data is already displayed
- **THEN** the cover keeps showing the last reading without an error screen or blank cover, selection/settings stay intact, cache is unchanged, and background retry waits for the next due slot (or a later stale cover reactivation)

#### Scenario: Cached reading remains usable offline
- **WHEN** the device is offline and the cover is showing a cached reading
- **THEN** background refresh failures keep the cached reading, the cover continues rendering, and the existing offline label remains shown

#### Scenario: Station disappears during background refresh
- **WHEN** a background refresh receives a genuine station-not-found error for the selected station
- **THEN** existing missing-station clearing removes the selection, returns any open/covered dashboard to the map as before, shows the cover's no-station placeholder, and disables further background cover work for that station

### Requirement: Summary completeness is validated before publish and cache

Before publishing or caching a fetched summary, the client SHALL require an explicit `water_level` object, non-empty matching `station.id` and `water_level.station_id` (case-insensitive), and a non-empty `water_level.unit`. Valid `latest: null`, omitted/empty trends/observations, and missing optional characteristics/navigation/location fields SHALL remain accepted.

#### Scenario: Missing or mismatched summary fields are rejected
- **WHEN** an HTTP 200 payload lacks `water_level`, has a mismatched or empty station ID/water-level station ID, or an empty unit
- **THEN** the response is treated as a parse/invalid-response failure, the last reading/cache stay intact, and nothing is published or cached

#### Scenario: Legitimately sparse summary remains valid
- **WHEN** a summary has matching IDs/unit and `latest: null`, empty trends/observations, and missing optional characteristics/navigation/location fields
- **THEN** validation succeeds and existing unavailable placeholders/cache behavior apply

### Requirement: Superseded responses cannot write cache

Cache writes SHALL happen only after controller token/selection/base revalidation on the main thread; a superseded or stale response SHALL NOT write cache even if its worker finishes after a newer request. Cache persistence SHALL remain best-effort so a disk failure does not invalidate a successful live result.

#### Scenario: Superseded completion cannot overwrite cache
- **WHEN** an older request for the same station/client finishes after a newer request or after selection/client/base supersession
- **THEN** the older response is discarded before cache commit and cannot overwrite the newer cache entry

#### Scenario: Cache write failure keeps live data
- **WHEN** cache persistence fails on disk while a successful validated summary was fetched
- **THEN** the live reading is still published to the cover/dashboard and the cache failure is logged best-effort

### Requirement: Successful cover refresh reuses dashboard state and offline label rule

A successful background refresh SHALL apply the payload through the existing populate and cache path, updating the cover reading, 24 h delta, offline indicator state, and base-scoped summary cache. The cover SHALL keep the existing offline label rule, showing it only when displayed data came from cache rather than newly marking previously live data offline on failure.

#### Scenario: Success updates cover, dashboard state, and cache
- **WHEN** a background cover refresh succeeds with a valid summary
- **THEN** the controller applies the payload through the existing populate/cache path, updating the cover reading, 24 h delta, offline indicator state, and base-scoped summary cache

#### Scenario: Live reading is not relabeled offline after failure
- **WHEN** a live reading was previously shown and a background refresh later fails
- **THEN** the live reading remains displayed without newly showing the cached `offline` label

### Requirement: Cover background refresh is packaged and documented within Sailfish constraints

The app SHALL use the Harbour-allowed `Nemo.KeepAlive 1.2` QML import and declare the required `libkeepalive` packaging dependency, SHALL keep the manual cover sync action unchanged, and SHALL document the battery/network behavior.

#### Scenario: Harbour-compatible packaging
- **WHEN** the Sailfish RPM is built and validated with `sfdk check`/Harbour checks
- **THEN** `Nemo.KeepAlive 1.2` and `libkeepalive` are accepted dependencies and no disallowed API/permission is introduced

#### Scenario: Documentation describes battery and network behavior
- **WHEN** a user or contributor reads README/About copy
- **THEN** they can see that cover refresh runs only while the cover is active at a 15-minute system-aligned scheduled cadence (~96 scheduled summary requests/day nominal; activation/manual refreshes can add requests), pauses when foreground/inactive/no station, retries immediately only on a later stale cover reactivation otherwise next due slot, keeps the last reading with existing offline semantics on failure, and retains the manual sync action

#### Scenario: No new user-visible untranslated strings and clean catalogs
- **WHEN** a clean committed build runs `lupdate` after the change
- **THEN** the German catalog has real translations for any new changelog strings, non-empty German entries, zero `unfinished` markers, and both translation catalogs remain unchanged by the clean build
