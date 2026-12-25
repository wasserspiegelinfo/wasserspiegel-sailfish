# Design

## Context

See `proposal.md` — Why and issue #18. The API summary endpoint already returns `characteristic_values` and `navigation_state`, but `rust/src/models.rs`, `StationMetrics::from_summary`, the summary cache, and `AppController` currently model only station/location/latest/trend/observations. `DashboardPage.qml` has a centered hero, deltas, period selector, `TrendGraph`, and station details; the lower area is mostly empty.

Mockup 2 (`/tmp/opencode/device/station-mockups/mockup-2-gauge-and-chart.png`) was reviewed with real Mannheim data and Sailfish Silica design language. User decisions:
- Adopt Mockup 2 chart + vertical gauge staff direction.
- Explain acronyms through **one global inline `ExpandingSection`** toggled by a visible info/legend button, not a separate page/modal.
- Show available characteristic values grouped as Mockup 2; trust server navigation state; keep existing level/trends/graph/favorites/offline behavior.

## Goals / Non-Goals

**Goals:**
- Parse/map/cache/FFI/expose characteristic values with metadata and server navigation state safely (explicit null/missing/legacy/non-finite-safe).
- Native Sailfish Silica station layout: compact split hero, contextual threshold graph, vertical gauge staff, grouped reference values, inline legend, deterministic edge-case behavior.
- Offline/cached behavior with honest historical cached states, station-switch/client-swap reset/NOTIFY correctness, German translations, tests and device verification.

**Non-Goals:**
- Recomputing navigation states client-side, backend/API changes, new network requests, map preview/cover/picker redesign, replacing existing period selector behavior, or inventing missing characteristic values.

## Decisions

### Rust model, mapping, FFI, and cache

- Add raw API structs with nullable-tolerant fields:
  - `StationCharacteristicRaw { shortname, longname, unit, value: Option<f64>, occurrences: Option<Vec<String>>, timespan_start: Option<String>, timespan_end: Option<String>, valid_from: Option<String> }` with `#[serde(default)]`; `characteristic_values: Option<Vec<...>>` on the summary response (`null`/missing -> empty), and `navigation_state: Option<NavigationStateRaw>` with optional state strings (`None`/null/non-object -> unknown). Do not default missing values to zero.
  - `StationCharacteristic { shortname, longname, unit, value: f64, occurrences: Vec<String>, timespan_start: Option<String>, timespan_end: Option<String>, valid_from: Option<String> }` domain type with **finite invariant**: `from_summary` drops entries with empty/whitespace shortname or `None`/null/non-finite value without failing the summary; preserves API order and metadata; empty longname is allowed.
  - `NavigationState { state_mnw_mhw: String, state_nsw_hsw: String }` normalized to `"low"|"normal"|"high"|"unknown"`; unrecognized/missing values -> `"unknown"`. Never compute from thresholds or freshness locally; server is authoritative.
  - `StationMetrics` and `FfiStationMetrics` gain characteristic list + navigation state; FFI maps `FfiCharacteristic` with `occurrences: Vec<String>` and optional dates represented as empty strings for QVariantMap. Rust unit tests/fixtures cover full Mannheim payload, explicit `null` `characteristic_values`/`navigation_state`/entry `value`, missing arrays, empty/non-finite-value entries dropped individually, missing/empty longname, multiple occurrences, unknown states, and server-state passthrough vs different thresholds.
- Cache: extend `SerializableMetrics` with `characteristic_values: Vec<SerializableCharacteristic>` and `navigation_state: SerializableNavigationState` using `#[serde(default)]`; deserialize cached navigation state leniently (`Option`/default) and normalize to unknown. Because only finite values enter domain metrics, NaN never reaches cache serialization. Wrap station summaries in a schema-versioned envelope carrying the normalized `api_base`; loads for another base are cache misses, and old unscoped station summary files are deliberately ignored (next successful fetch rewrites them scoped) so another server's data cannot leak across a base swap. Round-trip tests cover metadata, multiple occurrences, legacy scoped payloads missing fields, explicit null fields, unknown states, and base scoping/legacy unscoped ignore.

### Pure Rust gauge-height + chart-window helpers (host-testable)

Put shared classification and contextual chart math in `rust/src/graph.rs` (exposed via `lib.rs`/FFI for C++/QML) so branchy rules are unit-tested offline:
- `is_gauge_height_characteristic(shortname, unit, expected_unit) -> bool`: case-insensitive allowlist/classifier (`NNW`, `NW`, `MNW`, `MW`, `MHW`, `HHW`, `HW`, `HSW`, `M_I`, `M_II`, `GLW`; case-insensitive so `GlW` matches), requires finite value and `unit.eq_ignore_ascii_case(expected_unit)`. Depth/fairway values (`TuGLW`, `TuRNW`, any `Tu*` depth/unknown shortnames) and unknown shortnames return false for shared staff/chart scales; reference values/legend still show them.
- `station_chart_window(observations, series_min, series_max, unit, characteristics) -> ChartWindow { min, max, thresholds }`:
  - If fewer than 2 finite points or no finite series range: caller keeps existing empty graph behavior (`ChartWindow` None); no division by zero.
  - Let `span = max(series_max - series_min, 20.0)` (minimum floor span for flat/short series in cm); if units not cm? Use floor relative? Summary unit expected `cm`; for other units scale floor maybe use `20.0` only when `unit == cm`, else `max(span*0.25, 1.0)`? Simpler define helper generic: `floor = if unit.eq_ignore_ascii_case("cm") { 20.0 } else { 1.0 }`; `span = max(series_max - series_min, floor)`.
  - Candidate thresholds: gauge-height characteristics (above) only; include a threshold when its value lies within `[series_min - span, series_max + span]` (bounded one-span context window, excludes far historical extremes such as MHW 644/HSW 760/HHW 917 for Mannheim 198–274 while including MNW 132/GlW 155/MW 293). Deduplicate thresholds with equal value+label? Keep each candidate label/value sorted ascending for drawing; if multiple labels same value include each or merge visually in QML with collision logic.
  - Final axis range: `[min(series_min, min included threshold) - 0.10*span, max(series_max, max included threshold) + 0.10*span]`; if no thresholds included, padding `0.10*span` around series (or existing series range behavior). Output stable sorted threshold list with labels/values.
  - Unit tests: Mannheim-like 198–274/MNW132/MW293/GlW155 includes those; flat 2cm series uses 20cm floor; far extremes excluded; equal/duplicate thresholds; no characteristics; unit-mismatched/TuGLW/TuRNW ignored; <2 points/none returns empty/None; negative/zero values; all periods use same helper on sliced observations.
- Gauge staff plotting helpers: Rust can provide the ordered eligible gauges plus degenerate range padding rule (e.g., `gauge_span = max(max-min, 10.0)`; center single/equal values within padded range) or QML applies deterministic padding; numeric checks use `isFinite` so zero/negative levels are valid. Design decides JS helper in gauge component uses `isFinite` and `span = Math.max(max-min, 10)` and maps min/max with padded range; unit tests cover chart helper; gauge tests device/synthetic. Shared classifier decides eligible entries and ordering.

### C++ AppController and QML properties/NOTIFY

- Add Q_PROPERTYs:
  - `characteristicValues` — QVariantList ordered maps `{shortname,longname,unit,value,occurrences,timespanStart,timespanEnd,validFrom}`.
  - `navigationState` — QVariantMap `{stateMnwMhw,stateNswHsw}` default-initialized to `unknown`/`unknown` in constructor/members so QML never reads undefined before first load.
  - `chartWindow` or `chartThresholds`/`chartMin`/`chartMax` — computed via Rust `station_chart_window` from current series/characteristics/unit in `recomputeSeries()`; expose `chartThresholds` QVariantList and chart min/max (or overload existing `seriesMin`/`seriesMax`? Keep existing graph series bounds for existing tests; add `chartThresholds` + `chartMin`/`chartMax` used by new dashboard graph). Emit their NOTIFY signals (`chartWindowChanged`/`graphSeriesChanged`) together with series changes.
- Populate in `populateFromMetrics`/`loadCachedIntoView`; navigation state default unknown; reset in `resetDisplayValues()` ONLY on station identity changes/missing selection/legacy-pending resolution/API-base client swap—not on same-station `refresh()` start, preserving cached/displayed data on failed refresh. In `testConnection()` compare the probe's normalized `api_base` (via FFI `CoreClient::api_base()`) with the current client's normalized base: only when it changes, increment the station request generation, clear loading, reset map/dashboard/gauge state (including `resetDisplayValues()`), then start a fresh fetch with the new client; testing the same normalized base preserves displayed/in-flight context. Ensure `populateFromMetrics` emits `graphSeriesChanged`/`stationChanged`/chart NOTIFY after all new fields set, and TrendGraph repaints on threshold/window changes as well as series changes. No extra network requests; older cached summaries/servers without fields map empty/unknown.

### Dashboard layout and components (Sailfish Silica, Mockup 2)

Use native Silica (`SilicaFlickable`, `PullDownMenu`, `PageHeader`/`FavoriteButton`, `Label`, `Grid`/`Column`, `BackgroundItem`, `SectionHeader`, `DetailItem`, `Separator`, `ExpandingSection`, `Canvas`/`Rectangle`), no iOS/Material patterns:
- **Split hero**: current level large left; right-aligned stacked 24 h/3 d/7 d deltas (`Grid` to align labels/values); retain period buttons, offline/error notices, favorite star; helper `difference vs MW` only when both current level and MW are finite (`isFinite`, zero/negative valid) and the MW unit matches the summary unit; navigation state context lines with concrete non-color cues: Low = downward symbol/prefix, High = upward symbol/prefix, Normal = plain label, Unknown = neutral label/prefix; never color-only.
- **Chart + gauge band**: full-width flat translucent band with `TrendGraph` left and vertical gauge staff right; if gauge staff hidden, chart reclaims full width (layout binding). `TrendGraph.qml` accepts `chartMin`, `chartMax`, `thresholds` from C++/Rust helper; draws **manual dash segments** (`moveTo`/`lineTo` alternating segments; Sailfish Qt 5.6 has no `Canvas.setLineDash`) and compact axis labels (short date/time formats) sized for narrower chart; keeps existing slicing/downsampling/period behavior; repaints on `onGraphSeriesChanged`, `onThresholdsChanged`, `onChartWindowChanged`; near-overlapping threshold captions are deterministically nudged or omitted (lines remain drawn); no thresholds -> preserve existing full-width graph and empty-history behavior.
- **Vertical gauge staff** (`qml/components/GaugeStaff.qml`, registered in `wasserspiegel.pro` DISTFILES): eligible gauge-height entries from shared classifier + current level; deterministic padded range (`span = max(max-min, 10.0)`, centered if equal); markers with non-color style differences for low/average/flood/extreme groups (tick shape/line style/marker shape + labels, not color alone); current marker/label priority highest; coincident reference values merge into one label (e.g. `HSW/M_II 760`); label collision algorithm keeps non-crossing top-down order around the fixed current marker, nudges secondary labels within a bounded offset with explicit leader lines, and skips only when no nearby slot fits (value remains in reference list); handle current outside range by extending span; finite checks so 0/negative valid; text equivalents in reference values/legend.
- **Grouped reference values**: every characteristic entry rendered distinctly with its own shortname/plain label or API longname, value/unit, and present metadata; do not lossily merge HSW/M_II or NNW/NW if values/dates differ (identical entries may share a row only if all metadata same; simplest distinct rows). Groups: Averages (MNW/MW/MHW with `timespan_start`–`timespan_end`), Shipping & flood marks (recognized GlW/TuGLW/TuRNW/M_I/M_II/HSW with valid-from/context), Historical extremes (NNW/NW/HW/HHW with occurrences). Occurrences list joined localized comma-separated. Unknown shortnames—including unrecognized `Tu*`/`M_*` names—go to the generic group using API longname or shortname alone and never inherit depth wording; empty groups/metadata lines and the reference header when all groups are empty are omitted; no fabricated values.
- **Inline legend**: place info/legend `IconButton` immediately adjacent to the inline `ExpandingSection` **Legend & abbreviations** (near reference/gauge header); both toggle the same page-level `legendExpanded` boolean; `ExpandingSection.expanded` binds to it; info button has accessible name/state; ExpandingSection body is a flat non-scrolling `Column` (no nested Flickable/ListView) inside the page `SilicaFlickable`, and expanding scrolls/focuses the section into view. Content defines every acronym displayed (case-insensitive lookup; localized plain-language mappings for known PEGELONLINE shortnames, fallback to API longname when nonempty else shortname alone; units/metadata notes; TuGLW/TuRNW depth distinction), explains MNW–MHW / NSW–HSW semantics including server freshness evaluation and cached historical labels. Remains available when `characteristic_values` is empty to explain navigation states/Unknown; offline from cached data; German translations in `.ts`; no nested scrolling.

### Cached navigation semantics and edge behavior

- Server returns navigation state computed at response time; cached/offline states remain server values but UI labels/context clearly indicate "at last update"/offline (e.g., status caption `Normal at last update` or offline notice + legend explanation), not presented as live; app never locally flips them to Unknown (server Unknown values still shown neutral Unknown). Legend explains that server freshness/time window produces Unknown, while cached states reflect last evaluation.
- Missing `characteristic_values` / `navigation_state`: hide gauge staff/reference heading/groups if empty; navigation states Unknown; graph still works; legend still available to explain states; existing summary fields retained.
- Null/NaN current level: hero unavailable placeholder; current gauge marker omitted; reference markers remain if available.
- Station switch/list selection/missing/legacy-pending/client swap: reset characteristics/navigation/chart context to empty/unknown; same-station refresh preserves displayed context including failed refresh fallback; emit all NOTIFY groups.

### Tests, docs, version

- Rust tests as above (`task test`, `task lint`, `task smoke`), extend `rust/tests/live_smoke.rs` (`task test:live`) to verify live Mannheim characteristic/navigation fields; C++/QML build checks; device verification: Mannheim normal data against Mockup 2 (hero, chart thresholds, gauge staff, groups, nav states, info/legend toggle/flat scroll), partial/missing/unknown station (including no characteristics, empty longname, different HSW/M_II values, negative/zero level if fixture/station available), station switch clears context, same-station refresh failure preserves context, cached offline historical label/legend, client swap clears context, German runtime strings/width, portrait/landscape if feasible, accessibility names/touch targets, no regressions. If new QML component added, register in `wasserspiegel.pro` DISTFILES; run `lupdate` build, grep German `.ts` for `unfinished`, clear markers, commit `.ts`, verify final clean build leaves translations unchanged.
- Docs/upkeep: update `README.md`, `AboutPage.qml` (0.7.0), `rpm/wasserspiegel.spec` (0.7), translations; add reusable learnings if new issues found.

## Risks / Trade-offs

- **Canvas label collisions on dense stations** -> deterministic priority/merge/nudge/skip rules, current label prioritized, fallback text list; synthetic tests/device.
- **Context window algorithm** -> pure Rust helper with explicit floor/padding/one-span context rule and unit tests; far extremes remain on staff/reference.
- **Nullable/NaN API/cache payloads** -> Option parsing + finite domain invariant + drop invalid entries; explicit null tests; no zero coercion.
- **Cached nav freshness** -> explicit historical labeling and legend explanation; no local recompute; offline clarity.
- **Qt 5.6 Canvas limitations** -> manual dash drawing/compact labels; verify on device; full-width fallback when staff hidden.
- **Long German strings/small screen** -> wrapping/truncation/scroll, test German; flat non-scrolling legend body to preserve pull-down/gesture ownership.
- **Client swap/refresh state leaks** -> normalize base comparison, invalidate in-flight station generation/loading on real base change, scope summary cache by normalized base, reset only on identity/real client changes, preserve same-station/same-base refresh, NOTIFY ordering tests/device.

## Migration Plan

1. Rust models + pure gauge/chart helpers + tests; then cache + FFI + smoke in one compiling slice.
2. C++ properties/chart window/reset/NOTIFY + client-swap clear; build.
3. QML dashboard/gauge/TrendGraph/inline legend + `.pro` registration + German translations; device visual checks vs Mockup 2.
4. Docs/version/changelog, lupdate/unfinished cleanup, final clean-tree build/check/device verification; review/archive.
