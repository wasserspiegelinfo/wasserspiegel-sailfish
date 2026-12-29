# Proposal

## Why

The live `GET /api/v1/waters/ELBE/overview?period=P10D` response contains an active non-collectable station (`elbe-prelouc`, `km: -220.1`, `latest: null`) whose negative river kilometer is shown in River view as a negative distance and without a current metric. However, negative km alone is not invalid: LAHN has valid collectable gauges at negative kilometers (`lahn-marburg` at `-38.7` and `lahn-giessen-klarwerk` at `-3.2`) with fresh readings that must remain visible. The exclusion must therefore target negative-km stations that also have no latest metric, and the empty-state wording must reflect filtered-empty rivers such as OHRE.

## What Changes

- Omit stations with a finite negative `km` value **and** no latest metric (`latest: null`) from mapped `WaterOverview` results after contract validation, both on live fetch and when loading older cached water overviews; preserve API order, valid negative-km gauges with readings, and missing/non-finite km stations.
- Ensure stored water-overview cache payloads use the same shared predicate consistently.
- Update River view's empty-state message to `No stations to display` and count label to `%1 stations displayed` because filtered-empty rivers (OHRE) can have active API stations removed by the display filter; hiding the empty tally is explicit and counts/tallies are over retained rows.
- Add deterministic Rust tests for live mapping and cache store/load filtering, including preservation of order, valid negative-km readings, positive/zero/missing km, and direct serialized cache assertions.

## Capabilities

### Modified Capabilities

- `river-view`: River view station lists omit stations with negative river kilometers while preserving existing handling of missing/non-finite km and all other API order/status behavior.

## Impact

- **Code**: `rust/src/{domain,cache}.rs` and their tests; no controller, QML, translation, or release metadata changes expected.
- **API/Network**: No endpoint changes; the API response is still validated identically before filtering.
- **Users**: ELBE River view no longer shows the negative-km upstream station; cached ELBE entries are cleaned when loaded.
