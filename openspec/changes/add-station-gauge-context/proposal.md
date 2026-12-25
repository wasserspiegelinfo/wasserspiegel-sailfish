# Proposal

## Why

The station summary API now returns `characteristic_values` (river-gauge reference levels such as MNW, MW, MHW, HSW, HHW, GlW, TuGLW, Marke I/II, and historical extremes with dates/timespans) and server-computed `navigation_state`, but the station view ignores them. Users cannot see how the current reading compares with the river's normal/historical levels, and the lower half of the dashboard is unused (issue #18). The agreed Mockup 2 direction makes gauge context visible at a glance and adds an inline legend so acronyms are understandable without external research.

## What Changes

- **API + cache model**: Parse, map, expose to QML, and cache `characteristic_values` and `navigation_state` from `GET /api/v1/stations/{id}/summary`; preserve per-characteristic metadata (`valid_from`, `timespan_start`/`timespan_end`, `occurrences`) and tolerate older/missing payload fields. Do not recompute navigation states client-side.
- **Station dashboard layout (Mockup 2)**: Split hero with current level and a stacked 24 h/3 d/7 d delta column; compact trend graph with relevant characteristic threshold lines; a vertical *Pegellatte* gauge staff spanning the station's historical reference range with the current level marker; grouped reference-value sections for averages, shipping/flood marks, and historical extremes; retain period selector, favorite star, offline notices, and station metadata (`river`, `station`, `from source`, `Last measurement`).
- **Gauge context behavior**: Plot only gauge-height characteristics on the staff (not `TuGLW`, which is fairway depth below GlW); use API values/units/metadata verbatim; handle missing/partial/unknown characteristics without inventing values; dynamically avoid label collisions on the staff and hide groups whose values are absent.
- **Inline legend**: Add a visible info/legend button on the dashboard that toggles a single native Sailfish `ExpandingSection` titled **Legend & abbreviations** inline. It explains every acronym the dashboard uses in plain language (with units/metadata notes and the TuGLW distinction), explains the MNW–MHW and NSW–HSW navigation states, and falls back to the API `longname` for unknown shortnames.
- **Navigation state**: Display server-provided `state_mnw_mhw` and `state_nsw_hsw` labels (low/normal/high/unknown) in level-context/status wording; unrecognized or missing values render as unknown with neutral styling.
- **Offline and lifecycle**: Cache the new fields with existing station summary cache semantics, show them offline when cached, clear them on station switch/loading, and emit all affected QML NOTIFY signals.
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
