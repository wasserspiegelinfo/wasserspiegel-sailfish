# Design

## Context

The dashboard is a single `DashboardPage` pushed from the map, picker, or favorites page; `AppController::selectStation(id, name, water)` updates the selected station in place, persists it, adds it to recents, loads cached metrics, and refreshes from `GET /api/v1/stations/{id}/summary?period=P10D`. `StationMetrics` is parsed in `rust/src/domain.rs` from `StationSummaryResponse`, cached in `rust/src/cache.rs` in schema-versioned base-scoped envelopes, and exposed as `FfiStationMetrics` to C++ (`rust/src/lib.rs`, `src/appcontroller.{h,cpp}`).

wasserspiegel-api PR #31 adds to the summary `station` object: nullable primary `upstream_station_id`/`downstream_station_id`, main-flow `upstream_same_water_station_id`/`downstream_same_water_station_id`, and non-primary `connections`. Primary IDs follow manual/same-water/nearest priority and may enter cross-water branches or loops; the main-flow same-water IDs traverse the waterway from origin to mouth without leaving the water. The app currently has no navigation controls or model fields for these.

## Goals / Non-Goals

**Goals:**
- Step upstream/downstream along the same waterway from the station dashboard using the API-provided main-flow links.
- Reuse existing selection/persistence/cache/offline/error behavior and keep the dashboard as one page so Back returns to the preserved map.
- Tolerate older servers, old cached summaries, missing/null/malformed/legacy IDs, and endpoints with no neighbor.
- Keep parsing/validation/cache logic in host-testable Rust; keep QML controls accessible, localized, and testable on device.

**Non-Goals:**
- Branch/`connections` picker, manual override selection, or cross-water primary neighbor traversal.
- Backend/API changes or fetching neighbor metadata through extra endpoints beyond the normal summary request.
- Changing map behavior, recents/favorites rules, or dashboard reading/gauge layout beyond adding the navigation controls.

## Decisions

### Traverse main-flow same-water links only

Parse `upstream_same_water_station_id` and `downstream_same_water_station_id` from the summary `station` object; ignore the primary scalar fields and `connections` array for navigation. This matches issue #28 ("along the flow", "on each river") and the API contract that `*_same_water_station_id` stays on one water and terminates without cycles. Alternative: use primary `upstream_station_id`/`downstream_station_id` (rejected: may jump to a cross-water branch and loop at junctions). Alternative: expose a branch chooser now (out of scope; the primary/main-flow endpoints are enough for upstream/downstream comparison).

### Rust mapping, validation, and cache

Add optional raw fields on the summary station shape with lenient/default deserialization. In domain mapping, normalize each neighbor ID: trim, ignore empty/non-string values, require `is_valid_station_id` syntax, and reject legacy UUID syntax (`is_legacy_station_id`) so navigation can never issue a summary request for an unmigrated legacy ID. Valid IDs pass through as `Option<String>`/FFI empty string; invalid, missing, legacy, or explicit null becomes unavailable. Pure Rust unit tests cover valid slugs, null/missing fields, whitespace/empty, malformed IDs, uppercase/mixed-case legacy UUIDs, and non-string field shapes without failing the summary.

Store these as optional nullable fields in `SerializableMetrics` with `#[serde(default)]`, keep the existing cache schema version, and round-trip test present/absent/null values. A scoped cached summary written before these fields existed loads with no neighbor (buttons disabled) instead of being treated as corrupt or discarding offline data. No new cache file or API call is introduced. Expose the two IDs on `FfiStationMetrics` as strings (empty = unavailable), mirroring existing FFI sentinel style, and update bridge smoke/tests.

### AppController state and in-place navigation

Expose `Q_PROPERTY(QString upstreamStationId ... NOTIFY stationChanged)` and `downstreamStationId` (empty = unavailable), populated in `populateFromMetrics` from the FFI metrics. Clear both in `resetDisplayValues`/`clearSelectionForMissing`/client-swap reset so no previous station's links remain during selection/loading, and include them with the existing `stationChanged` NOTIFY group; no separate signal is needed because DashboardPage already binds `stationChanged`-derived properties.

Add `Q_INVOKABLE void moveToAdjacentStation(const QString &id)` (or equivalent) called by the dashboard buttons. It guards empty/same-as-current/legacy/invalid IDs and delegates to the existing `selectStation` flow so selection persistence, recents, cache-first load, refresh generation, favorites/quick-access rebuilds, cover, and error/station-missing handling are reused. Before calling `selectStation`, resolve neighbor name/water case-insensitively from in-memory metadata (`m_stationList`, map stations/overview, bundled metadata, recents/favorites) so the header/recents do not briefly show blank metadata; if unknown, call `selectStation(id, "", "")` and let the summary fetch fill it. On successful network populate (`persist=true`), reconcile any matching recent-station record with the fetched name/water and persist/sync/emit recents and quick access so a neighbor first reached without catalog metadata gets canonical metadata. Moving never pushes a new page.

### Dashboard controls

Add two icon-only native Sailfish `IconButton`s with arrow icons near the dashboard header (upstream on the left using a left arrow, downstream on the right using a right arrow), disabled when the corresponding property is empty. Keep them visible on every station dashboard so the controls are predictable and discoverable, including at river endpoints (disabled) and on older servers (both disabled). Tapping calls `moveToAdjacentStation` with the corresponding ID. Buttons are also disabled while `loading` is true or `legacySelectionPending` to avoid racing rapid multi-hop taps before the new summary links arrive. Because they are icon-only, provide `Accessible.name` and tooltip/accessibility text naming each direction ("Upstream station"/"Downstream station", German `Flussaufwärts`/`Flussabwärts`), touch-target sizing matching Sailfish `IconButton`/existing controls, and non-color distinction via distinct left/right icons and labels. Verify the theme arrow icons exist in the SDK/device theme and use accessible arrow glyphs as fallback if needed. Keep the existing header/favorite/star layout and pull-down menu intact; verify header/icon-button spacing and touch targets in portrait, landscape, and German.

### Offline, errors, and lifecycle

Neighbor selection follows existing station selection semantics: cached neighbor summary loads immediately (buttons reflect cached links), then refreshes; if offline with no cached summary, dashboard shows existing error/unavailable placeholders and no buttons from the previous station; if a neighbor request returns genuine station-not-found, existing `clearSelectionForMissing` clears selection and pops the dashboard to the map. On same-station refresh, existing displayed summary (and navigation links) remain until replacement or failed fallback; on station switch/move, links reset with all other display values. Client/base swaps reset links until a fresh summary for the new server loads. Current dashboard summary cache is base-scoped, so cached neighbor links never come from another server.

### Documentation and verification

Update `README.md` (document dashboard upstream/downstream navigation, main-flow only, endpoint/old-server disabled behavior, offline cache), About changelog and RPM version (`0.8.0`/`0.8`) and German translations (no `unfinished` markers in `harbour-wasserspiegel-de.ts`). Verify host tests (`task test`, `task lint`, `task smoke` with `WASSERSPIEGEL_API`), clean-tree `task build`/`sfdk check`, and device flows: middle station both buttons, endpoints disabled, multi-hop along a river, back returns to preserved map viewport/preview, recents/saved/cover/favorites/quick access updates, cached offline neighbor, missing cache offline error, old server/old cache disabled, station-not-found neighbor clears and pops, rapid taps ignored while loading, client swap resets links, German labels and touch targets.

## Risks / Trade-offs

- **Main-flow-only ignores useful cross-water branch neighbors** -> Deliberate per issue scope; future branch chooser can use `connections` without changing stored fields. Endpoints show disabled button instead of jumping rivers.
- **Neighbor name/river unavailable before fetch** -> Resolve from in-memory catalog/map/bundled data, otherwise show ID/empty briefly and reconcile recents on fetched summary; verify no blank/stale header on device. Existing refresh fills canonical metadata.
- **Old cached summary has no links until refresh** -> Additive optional cache fields default to unavailable; fetch refresh enables buttons after a successful summary. Document that older servers/caches show disabled navigation.
- **Rapid taps could race selections** -> Reset links on station switch and disable buttons while loading; existing generation counter discards stale responses.
- **Icon-only buttons may be ambiguous or unavailable in the theme** -> Use distinct left/right arrow icons, verify the Sailfish theme icon exists on the SDK/device, fall back to an accessible arrow glyph if needed, and always provide direction-specific accessible names/tooltips and German translations.
- **Neighbor station missing/inactive** -> Existing station-not-found clears selection and returns to map; inactive station summary shows unavailable readings with navigation links as provided by API.
- **Rollback** -> Additive summary/cache/UI fields only; removing the feature leaves optional fields in cached JSON that older readers ignore via `serde` defaults. No migration or settings format break.
