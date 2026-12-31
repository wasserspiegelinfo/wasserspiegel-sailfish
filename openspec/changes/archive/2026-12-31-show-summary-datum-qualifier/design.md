# Design

- Parse `water_level.datum` in `WaterLevelSummary` with a lenient optional-string deserializer and `#[serde(default)]`, then normalize it with the existing `normalize_datum` (`gauge`/`normalnull`, absent/null/unknown -> empty) so wire and cache semantics match the map overview.
- Add `datum: String` to `StationMetrics` and `FfiStationMetrics`. Cache it as a nullable/defaulted string field inside the existing schema-version-1 summary payload: older caches missing the field load as empty, explicit null defaults to empty, and valid values round-trip without requiring a cache format bump.
- Expose `Q_PROPERTY(QString datum READ datum NOTIFY stationChanged)` in `AppController`; set it in `populateFromMetrics` and clear it in `resetDisplayValues` so station changes, missing selections, and client swaps cannot leak the previous station's datum.
- QML helper/condition mirrors the map card exactly: append localized `above NN` only when `datum === "normalnull"`; `gauge`, empty, and null render plain `<value> <unit>`. The cover uses `appController.unit || "cm"` and appends the same qualifier.
- Tests: fixture for `normalnull`, inline cases for `gauge`, null, and absent; assert normalized datum through `StationMetrics`, FFI, and cache round-trip/legacy fallback. Keep all tests offline.
