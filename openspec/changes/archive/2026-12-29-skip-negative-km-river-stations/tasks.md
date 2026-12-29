# Tasks

## 1. Filter negative-km stations from River view data

- [x] 1.1 Add a pure domain helper/call in `rust/src/domain.rs` to drop stations with finite negative `km` and no latest metric after `WaterOverview` contract validation in `from_response`; keep valid negative-km gauges with readings;
- [x] 1.2 Share the same predicate in `rust/src/cache.rs` when loading older cached water overviews and when storing, keeping order and missing/non-finite km stations unchanged;
- [x] 1.3 Add deterministic Rust unit tests covering live mapping and cache store/load with negative km, a negative-km gauge with a reading that survives, order preservation, positive/zero/missing km retention, direct serialized-row assertions, and other sparse fields; verify `task test`, `task lint`, and `task smoke` (or host bridge checks);
- [x] 1.4 Update River view filtered-empty message to `No stations to display` and count label to `%1 stations displayed`, translate both in both catalogs, and clarify retained counts/tallies/hidden empty tally and retained-row scenarios in the spec delta.

## Verification notes

- Live `GET /api/v1/waters/{ELBE,LAHN,OHRE}/overview?period=P10D` inspected on 2026-12-29: ELBE `elbe-prelouc` (`km: -220.1`, `latest: null`) and OHRE `ohre-louny` (`km: -61.4`, `latest: null`) are filtered; LAHN valid gauges `lahn-marburg` (`km: -38.7`, 216 cm) and `lahn-giessen-klarwerk` (`km: -3.2`, 296 cm) remain listed.
- `cargo test` (domain/cache negative-km-without-metric and surviving negative-km reading tests), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, live `task smoke`, clean `lupdate`, and Sailfish SDK build passed.
- GPT Sol final review confirmed no remaining BLOCKER/HIGH/MEDIUM findings; PR #48 merged as `fbb36a5`; resulting specs validated after archive.
