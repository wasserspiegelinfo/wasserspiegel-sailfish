# Tasks

## 1. Filter negative-km stations from River view data

- [x] 1.1 Add a pure domain helper/call in `rust/src/domain.rs` to drop stations with finite negative `km` and no latest metric after `WaterOverview` contract validation in `from_response`; keep valid negative-km gauges with readings;
- [x] 1.2 Share the same predicate in `rust/src/cache.rs` when loading older cached water overviews and when storing, keeping order and missing/non-finite km stations unchanged;
- [x] 1.3 Add deterministic Rust unit tests covering live mapping and cache store/load with negative km, a negative-km gauge with a reading that survives, order preservation, positive/zero/missing km retention, direct serialized-row assertions, and other sparse fields; verify `task test`, `task lint`, and `task smoke` (or host bridge checks);
- [x] 1.4 Update River view filtered-empty message to `No stations to display` and count label to `%1 stations displayed`, translate both in both catalogs, and clarify retained counts/tallies/hidden empty tally and retained-row scenarios in the spec delta.

## Verification notes

- Live `GET /api/v1/waters/ELBE/overview?period=P10D` inspected on 2026-12-29: `elbe-prelouc` has `km: -220.1` and `latest: null`; other ELBE stations with `latest: null` keep non-negative km and remain listed.
- `cargo test` (`domain::tests::maps_water_overview_omits_negative_km_stations_preserving_order`, `cache::tests::water_overview_cache_omits_negative_km_stations_on_store_and_load`), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and live `task smoke` passed.
