# Tasks

## 1. Carry summary datum through Rust and C++

- [x] 1.1 Add lenient `datum` parsing to `WaterLevelSummary` and normalize it into `StationMetrics.datum` with `normalize_datum`.
- [x] 1.2 Persist `datum` in the station summary cache with backward-compatible defaults and normalize on load; expose it through `FfiStationMetrics` conversions.
- [x] 1.3 Expose `AppController.datum`, populate it from FfiStationMetrics, and clear it in display reset paths.
- [x] 1.4 Add fixture/tests covering absent, null, `gauge`, and `normalnull` datum through summary mapping, FFI, and cache round-trip/legacy loading; run `task test` and `task lint`.

## 2. Display qualifier on dashboard and cover

- [x] 2.1 Show `above NN` on the dashboard hero current level only when `appController.datum === "normalnull"`, matching `MapPage`/`RiverPage`.
- [x] 2.2 Show the same qualifier on the active cover level using `appController.unit`.
- [x] 2.3 Add German translations for `above NN` in the CoverPage and DashboardPage catalogs and verify zero unfinished entries for new strings.

## 3. Verification

- [x] 3.1 Run offline Rust tests and lint; verify QML bindings and translation catalogs; record any device-only check if hardware/build is unavailable.
