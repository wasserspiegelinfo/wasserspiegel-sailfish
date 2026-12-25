# Proposal

## Why

The station summary API now returns `characteristic_values` (river-gauge reference levels such as MNW, MW, MHW, HSW, HHW, GlW, TuGLW, Marke I/II, and historical extremes with dates/timespans) and server-computed `navigation_state`, but the station view ignores them. Users cannot see how the current reading compares with the river's normal/historical levels, and the lower half of the dashboard is unused (issue #18). The agreed Mockup 2 direction makes gauge context visible at a glance and adds an inline legend so acronyms are understandable without external research.

## What Changes

- **API + cache model**: Parse, map, expose to QML, and cache `characteristic_values` and `navigation_state` from `GET /api/v1/stations/{id}/summary`; preserve per-characteristic metadata (`valid_from`, `timespan_start`/`timespan_end`, `occurrences`), handle explicit null/missing fields, and drop entries with empty shortname or missing/non-finite values so only finite values cross domain/cache/FFI/QML. Do not recompute navigation states client-side.
- **Station dashboard layout (Mockup 2)**: Split hero with current level and a stacked 24 h/3 d/7 d delta column; compact trend graph with relevant characteristic threshold lines; a vertical *Pegellatte* gauge staff spanning the station's historical reference range with the current level marker; grouped reference-value sections for averages, shipping/flood marks, and historical extremes; retain period selector, favorite star, offline notices, and station metadata (`river`, `station`, `from source`, `Last measurement`).
- **Gauge context behavior**: Use one case-insensitive gauge-height classifier and unit-compatible allowlist across staff, chart, and helper context; exclude depth values (`TuGLW`, `TuRNW`) and unknown shortnames from shared scales; keep every API value in reference values with its own metadata (no lossy merging); handle missing/partial/unknown/equal/single values without inventing values or divide-by-zero, with deterministic collision priority (current marker first).
- **Inline legend**: Add a visible accessible info/legend button colocated with a single native Sailfish `ExpandingSection` titled **Legend & abbreviations** inline; both share one page-level expanded state and the section body is a flat non-scrolling `Column` owned by the page `SilicaFlickable`. It explains every displayed acronym in plain language (units/metadata notes, TuGLW/TuRNW fairway-depth distinction), explains the MNW–MHW and NSW–HSW navigation states (including server-evaluated freshness), and falls back to API `longname` or shortname alone for unknown entries. It remains available when a station has no characteristics.
- **Navigation state**: Display server-provided `state_mnw_mhw` and `state_nsw_hsw` labels (low/normal/high/unknown) in level-context/status wording; unrecognized or missing values render as unknown with neutral styling.
- **Offline and lifecycle**: Cache the new fields (finite values only; absent fields map empty/unknown), show them offline, label cached navigation states as from the last update rather than live, preserve displayed gauge context during same-station refresh (including failed refresh fallback), clear on station switch/missing selection/legacy-pending/API-base swap, and emit all affected NOTIFY groups.
- **Upkeep**: German translations for all new legends/labels/states, dashboard/README/About/RPM changelog/version updates, Rust fixtures/tests and device verification.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `api-client`: Summary response mapping and cache round-trip for `characteristic_values` metadata and `navigation_state`, including missing/partial/unknown handling and no client recomputation.
- `water-level-dashboard`: Station view level-context layout (split hero, threshold-aware graph, vertical gauge staff, grouped reference values), server navigation-state display, inline expandable global abbreviations legend with info button, missing-data behavior, and reset/NOTIFY rules.

## Impact

- **Code**: `rust/src/{models,domain,cache,lib}.rs` (schemas/types/FFI/cache/tests); `src/appcontroller.{h,cpp}` (properties, reset, NOTIFY); `qml/pages/DashboardPage.qml`, `qml/pages/TrendGraph.qml`, a reusable gauge/legend component if warranted, `translations/harbour-wasserspiegel{-de,}.ts`; `README.md`, `qml/pages/AboutPage.qml`, `rpm/wasserspiegel.spec`.
- **API**: No backend changes; consumes existing fields from `GET /api/v1/stations/{id}/summary?period=P10D` (`characteristic_values`, `navigation_state`). Older servers/older cached payloads missing fields degrade to hidden gauge/reference sections and unknown navigation states.
- **Users**: Station view shows hydrological context and a discoverable inline legend; remains fully usable offline with cached summary data; no new network requests.
- **Out of scope**: Backend/API changes; recomputing navigation states locally; map preview/cover/picker redesign beyond shared model data; replacing existing trend period behavior; changing station favorites/selection flows.
