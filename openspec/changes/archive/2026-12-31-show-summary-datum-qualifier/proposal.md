# Proposal

## Why

Issue #26: the map preview card qualifies centimeter values as `above NN` when the API reports `datum: "normalnull"`, but the dashboard hero and active cover always display plain `cm`. The map-only implementation was flagged as a known limitation in the map landing-page design; the summary model, cache, bridge, and controller never carried `water_level.datum`.

## What Changes

- Parse `water_level.datum` leniently from the station summary (`gauge`, `normalnull`, or absent/null), normalizing unknown/absent values to an empty string.
- Carry the normalized datum through `StationMetrics`, the base-scoped summary cache, the cxx bridge, and the C++ controller (`appController.datum`), including reset/NOTIFY behavior on station changes.
- Show the same `above NN` qualifier on the dashboard hero level and active cover level only when datum is `normalnull`; `gauge`, absent, and null datum keep the plain unit label. Cover uses the controller unit consistently.
- Add deterministic fixture/tests for absent, null, `gauge`, and `normalnull` summary datum behavior, including cache round-trip/legacy load and FFI propagation.
- Add the German translation for `above NN` in the dashboard and cover contexts.

## Capabilities

### Modified Capabilities

- `api-client`: Summary mapping, cache round-trip, and bridge propagation preserve normalized datum.
- `water-level-dashboard`: Dashboard and cover display the `above NN` qualifier for Normalnull summaries consistently with the map card.

## Impact

- **Code**: `rust/src/{models,domain,cache,lib}.rs`, `src/appcontroller.{h,cpp}`, `qml/pages/DashboardPage.qml`, `qml/cover/CoverPage.qml`, translation catalogs, tests/fixtures.
- **API/Network**: No endpoint change; consumes the already documented nullable `water_level.datum`.
- **Users**: Normalnull stations are identifiable on the dashboard and cover; gauge/unknown stations are unchanged.
