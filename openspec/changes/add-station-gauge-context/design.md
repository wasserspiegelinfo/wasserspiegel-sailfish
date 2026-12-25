# Design

## Context

See `proposal.md` — Why, and issue #18. The API summary endpoint already returns `characteristic_values` and `navigation_state`, but `rust/src/models.rs`, `StationMetrics::from_summary`, the summary cache, and `AppController` currently model only station/location/latest/trend/observations. The station view in `qml/pages/DashboardPage.qml` has a centered hero, deltas, period selector, `TrendGraph`, and station details; the lower area is mostly empty.

Mockup 2 (`/tmp/opencode/device/station-mockups/mockup-2-gauge-and-chart.png`) was reviewed with Gemini Helium using real Mannheim data and Sailfish Silica design language. User decisions:
- Adopt Mockup 2's chart + vertical gauge staff direction.
- Explain acronyms through **one global inline `ExpandingSection`** toggled by a visible info/legend button, not a separate page/modal.
- Show available characteristic values grouped as mockup 2; trust server navigation state; keep existing level/trends/graph/favorites/offline behavior.

## Goals / Non-Goals

**Goals:**
- Parse/map/cache/FFI/expose characteristic values with metadata and server navigation state safely (missing/unknown/legacy-compatible).
- Native Sailfish Silica station layout: compact split hero, contextual threshold graph, vertical gauge staff, grouped reference values, inline legend, graceful partial/missing data handling.
- Offline/cached behavior, station-switch reset/NOTIFY correctness, German translations, tests and device verification.

**Non-Goals:**
- Recomputing navigation states client-side, backend/API changes, new network requests, map preview/cover/picker redesign, replacing existing period selector behavior, or inventing missing characteristic values.

## Decisions

### Rust model, mapping, FFI, and cache

- Add API/domain structs for characteristics and navigation state:
  - `StationCharacteristic { shortname, longname, unit, value: f64, occurrences: Option<Vec<String>>, timespan_start: Option<String>, timespan_end: Option<String>, valid_from: Option<String> }`, deserialized with missing fields tolerated; keep API order. Empty/missing `characteristic_values` defaults to `vec![]`.
  - `NavigationState { state_mnw_mhw: String, state_nsw_hsw: String }` parsed from the API's `low|normal|high|unknown` strings; normalize missing/unrecognized/empty values to `"unknown"` (never compute from thresholds locally; server is authoritative).
  - `StationMetrics` and `FfiStationMetrics` gain characteristic list + navigation state; `From`/FFI mapping preserves every metadata field and order, converting optional strings to empty strings on FFI as existing models do or exposing Vec<FfiCharacteristic> with `occurrences: Vec<String>` and optional dates encoded as empty strings for C++->QVariantMap. Keep value finite check: non-finite value entries are skipped or preserved as NaN? Prefer preserving but skip malformed non-finite values for rendering; parse failure shouldn't fail entire summary when characteristics are absent/partial. Parse tests cover full Mannheim-like payload, empty/missing arrays, partial metadata, unknown shortnames, unrecognized/missing navigation states.
- Cache: extend `SerializableMetrics` with `characteristic_values: Vec<SerializableCharacteristic>` and `navigation_state: SerializableNavigationState` using `#[serde(default)]` so previous v2 cached summaries missing them deserialize to empty/unknown (legacy cache remains readable; no cache wipe). Round-trip tests cover metadata, absent fields, unknown states, and nullable existing fields. Cache writes preserve new fields; new cache version only if incompatibility appears (none expected).

### C++ AppController

- Add Q_PROPERTYs `characteristicValues` (QVariantList of `{shortname,longname,unit,value,occurrences,timespanStart,timespanEnd,validFrom}`) and `navigationState` (QVariantMap `{stateMnwMhw, stateNswHsw}`), populated in `populateFromMetrics`/`loadCachedIntoView` from `FfiStationMetrics`, reset to empty/unknown in `resetDisplayValues` on station switch/loading, and emitted via existing `stationChanged` (or dedicated NOTIFY signals if added; ensure every bound property emits its own signal group). Include cached data offline; no new requests.
- Keep glue thin: no local navigation-state computation, no server threshold recalculation; `isStale`/`latest` behavior unchanged. For older summaries without fields, properties are empty/unknown.

### Dashboard layout and components (Sailfish Silica, Mockup 2)

Implement with native Silica (`SilicaFlickable`, `PullDownMenu`, `PageHeader`/`FavoriteButton`, `Label`, `Grid`/`Column`, `BackgroundItem`, `SectionHeader`, `DetailItem`, `Separator`, `ExpandingSection`, `Canvas`/`Rectangle`) and no iOS/Material patterns:
- **Split hero**: top row presents current level large on the left and a 3-row right-aligned stack of 24 h / 3 d / 7 d deltas; keep `Last measurement`/offline/error notices and keep favorite star in header.
- **Context summary**: localized navigation state lines (MNW–MHW / NSW–HSW) and helper context where available (e.g., distance to MW if MW present); unknown/missing states render neutral `Unknown`.
- **Chart + gauge band**: a full-width native translucent band containing `TrendGraph` on the left and vertical gauge staff (`Canvas`/component) on the right; keeps 24 h/3 d/10 d period buttons. `TrendGraph` gains optional threshold inputs (label + value + color/style), drawn as dashed/labeled lines only when within/of relevance to the visible series range. Choose a contextual chart range from observations plus nearest contextual thresholds (e.g., MNW/MW/GlW) with a bounded margin so far extremes (HHW/HW/NNW) do not compress the series; threshold lines outside the contextual range are omitted from the chart but remain on staff/reference list. Period switching reuses existing history/downsample behavior and retains thresholds.
- **Vertical gauge staff**: derive from available gauge-height characteristics (exclude `TuGLW`, which is fairway depth below GlW, not gauge height) plus current latest value; span min..max inclusive of latest; plot markers for available shortnames (NNW/NW, MNW, GlW, MW, MHW, M_I/M_II, HSW, HW, HHW, etc.) with color/style distinction for low/average/flood/extreme context; label collision handling via vertical nudging/skipping secondary labels while preserving markers; labels remain readable at small screen widths and German text.
- **Grouped reference values**: sections using `SectionHeader`/`DetailItem`/flat rows:
  - *Averages*: MNW, MW, MHW with values/units and timespan (`timespan_start`–`timespan_end`).
  - *Shipping & flood marks*: GlW, TuGLW, M_I, HSW/M_II with valid-from/historical context.
  - *Historical extremes*: NNW/NW, HW, HHW with occurrences dates.
  - Unknown shortnames -> generic reference group using API longname/unit/metadata; absent groups omitted; never fabricate values; metadata text shown only when provided.
- **Inline legend**: visible info/legend `IconButton` near the reference/gauge context (touch-sized `Theme.itemSizeSmall`/platform pattern, accessible name) toggles one `ExpandingSection` titled **Legend & abbreviations** placed inline on the dashboard (collapsed by default; state local to page). Content is a scrollable/flat list of definitions for all acronyms displayed, using localized plain-language mappings for known PEGELONLINE names and API `longname` fallback for unknown; explains MNW–MHW and NSW–HSW navigation state semantics, unknown/stale handling, and TuGLW distinction; works from cached data offline; all new strings added to English QML `qsTr` and German `.ts` (real translations).

### Data/edge behavior

- Missing `characteristic_values`/`navigation_state`: hide gauge staff and reference groups if empty; graph renders normally; navigation labels show Unknown; existing summary fields still show.
- Current level null/NaN: hero shows unavailable placeholder as today; gauge staff still shows reference markers if available or hides if none; current marker omitted.
- Stale/unknown latest or states: use API-provided states; unknown neutral styling.
- Station switch: `resetDisplayValues()` clears characteristics/navigation state and QML bindings before new fetch/cache load; `stationChanged`/NOTIFY groups emitted appropriately (review-learnings).
- Legacy cache: cached metrics without new fields load as empty/unknown; offline dashboard shows existing fields with graceful absence rather than error.
- Accessibility: Canvas drawing has textual equivalents in reference values/legend; buttons touch-sized and named; German width/wrapping checked on device.

### Tests, docs, version

- Rust unit tests for response parsing, metadata preservation, missing/partial/unknown fields, cache round-trip/legacy cache, FFI mapping (`task test`, `task lint`, `task smoke`).
- QML/device verification on phone: Mannheim normal data renders hero, graph thresholds, gauge staff, all groups, legend toggle, navigation states; switch to another station with missing/partial/unknown characteristics (e.g., station without characteristics or mocked fixture/settings/cache) clears stale context; offline cached display; German runtime strings; portrait and if feasible landscape; performance/Canvas label collision check.
- Update `README.md`, `AboutPage.qml` version/changelog (next minor 0.7.0), `rpm/wasserspiegel.spec` version/changelog (0.7), translations; add relevant reusable lessons to `docs/review-learnings.md` if found.

## Risks / Trade-offs

- **Canvas label collisions on dense stations** -> deterministic nudge/skip rules and keep complete textual reference values/legend; test with Mannheim and synthetic clustered values.
- **Threshold chart range choice** -> contextual bounded range avoids flattening; explicit tests for far extremes and absent thresholds; staff/reference list remains source of truth.
- **Missing/partial API data** -> optional defaults, hide empty sections/states Unknown; avoid treating legacy cache as corrupt.
- **Long German strings / small screen** -> wrap/truncate with `Theme` styles, test German on device, keep info/legend section scrollable.
- **Old cached/old server payloads** -> `serde(default)` compatibility; no new network calls; summary remains backward compatible.
- **Canvas accessibility** -> equivalent text in reference values/legend; touch targets verified.

## Migration Plan

1. Rust models/domain/FFI/cache + tests and smoke update.
2. C++ properties/populate/reset/NOTIFY + build.
3. QML `DashboardPage`/`TrendGraph`/new gauge component + inline legend + German translations; device visual checks against Mockup 2.
4. Docs/version/changelog and final host/device verification; review and archive.
