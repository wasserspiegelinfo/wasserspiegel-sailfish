# Proposal

## Why

The live `GET /api/v1/waters/ELBE/overview?period=P10D` response contains an active station (`elbe-prelouc`, `km: -220.1`, `latest: null`) whose negative river kilometer is shown in River view as a negative distance and without a current metric. River view should not list stations with invalid negative river kilometers.

## What Changes

- Omit stations whose `km` is negative from mapped `WaterOverview` results after contract validation, both on live fetch and when loading older cached water overviews; preserve API order for remaining stations and keep missing/non-finite km stations listed as before.
- Ensure stored water-overview cache payloads omit negative-km stations consistently.
- Add deterministic Rust tests for live mapping and cache load/store filtering, including preservation of order, positive/missing km, and other sparse values.

## Capabilities

### Modified Capabilities

- `river-view`: River view station lists omit stations with negative river kilometers while preserving existing handling of missing/non-finite km and all other API order/status behavior.

## Impact

- **Code**: `rust/src/{domain,cache}.rs` and their tests; no controller, QML, translation, or release metadata changes expected.
- **API/Network**: No endpoint changes; the API response is still validated identically before filtering.
- **Users**: ELBE River view no longer shows the negative-km upstream station; cached ELBE entries are cleaned when loaded.
