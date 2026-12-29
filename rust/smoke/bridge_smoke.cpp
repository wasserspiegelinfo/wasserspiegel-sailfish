// Host-side smoke test for the cxx bridge: proves the generated header,
// staticlib and error mapping work end-to-end without the SFOS SDK.
//
// Run via `task smoke` (or `task test:all`) from the repo root; it hits
// the live public API using WASSERSPIEGEL_API from .envrc (no token).

#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <stdexcept>
#include <string>

#include "wasserspiegel_core.h"

namespace {

std::string requireEnvOrArg(const char *name, int argc, char **argv, int argIndex)
{
    if (argc > argIndex && argv[argIndex] && argv[argIndex][0] != '\0')
        return std::string(argv[argIndex]);
    const char *env = std::getenv(name);
    if (env && env[0] != '\0')
        return std::string(env);
    std::fprintf(stderr, "missing %s: pass it as argument %d or export %s (see .envrc)\n",
                 name, argIndex, name);
    std::exit(2);
}

} // namespace

int main(int argc, char **argv)
{
    const std::string base = requireEnvOrArg("WASSERSPIEGEL_API", argc, argv, 1);
    try {
        // Deterministic fixture check: a wrong-case recent/favorite hint must
        // supply labels without changing the API-provided neighbor ID spelling.
        rust::Vec<wasserspiegel::FfiRecentStation> noAuthoritative;
        rust::Vec<wasserspiegel::FfiRecentStation> fixtureHints;
        wasserspiegel::FfiRecentStation staleHint;
        staleHint.id = "RHEIN-MANNHEIM";
        staleHint.name = "OLD HINT";
        staleHint.water = "RHEIN";
        fixtureHints.push_back(staleHint);
        auto fixtureResolved = wasserspiegel::resolve_station_metadata(
            "rhein-mannheim",
            rust::Slice<const wasserspiegel::FfiRecentStation>(noAuthoritative),
            rust::Slice<const wasserspiegel::FfiRecentStation>(fixtureHints));
        if (fixtureResolved.empty()
            || std::string(fixtureResolved[0].id) != "rhein-mannheim"
            || std::string(fixtureResolved[0].name) != "OLD HINT") {
            std::fprintf(stderr, "stale metadata hint overrode wire neighbor ID\n");
            return 1;
        }

        // Deterministic fixture check: catalog-derived water suggestions and
        // Unicode case-folded filtering preserve exact catalog spelling.
        rust::Vec<wasserspiegel::FfiStationSummary> waterCatalog;
        const auto addWaterStation = [&](const char *id, const char *water) {
            wasserspiegel::FfiStationSummary station;
            station.id = id;
            station.name = id;
            station.water = water;
            station.km = std::nan("");
            station.latitude = 0.0;
            station.longitude = 0.0;
            waterCatalog.push_back(station);
        };
        addWaterStation("s1", "Rhein");
        addWaterStation("s2", "RHEIN");
        addWaterStation("s3", "Straße");
        addWaterStation("s4", "Neckar");
        addWaterStation("s5", "Donau");
        addWaterStation("s6", "Main");
        addWaterStation("s7", "Mül");
        rust::Vec<wasserspiegel::FfiRecentStation> waterFavorites;
        wasserspiegel::FfiRecentStation waterFavorite;
        waterFavorite.id = "s1";
        waterFavorite.name = "S1";
        waterFavorite.water = "Rhein";
        waterFavorites.push_back(waterFavorite);
        waterFavorite.id = "absent";
        waterFavorites.push_back(waterFavorite);
        waterFavorite.id = "s2";
        waterFavorite.name = "S2";
        waterFavorite.water = "RHEIN";
        waterFavorites.push_back(waterFavorite);
        const auto waterSuggestions = wasserspiegel::search_waters(
            rust::Slice<const wasserspiegel::FfiStationSummary>(waterCatalog),
            rust::Slice<const wasserspiegel::FfiRecentStation>(waterFavorites),
            "", 7, 5);
        if (!waterSuggestions.suggestions
            || waterSuggestions.results.size() != 5
            || std::string(waterSuggestions.results[0]) != "Rhein"
            || std::string(waterSuggestions.results[1]) != "RHEIN") {
            std::fprintf(stderr, "water search suggestion fixture failed\n");
            return 1;
        }
        rust::Vec<wasserspiegel::FfiRecentStation> noWaterFavorites;
        const auto waterFiltered = wasserspiegel::search_waters(
            rust::Slice<const wasserspiegel::FfiStationSummary>(waterCatalog),
            rust::Slice<const wasserspiegel::FfiRecentStation>(noWaterFavorites),
            " STRASSE ", 7, 5);
        if (waterFiltered.suggestions
            || waterFiltered.results.size() != 1
            || std::string(waterFiltered.results[0]) != "Straße") {
            std::fprintf(stderr, "water search case-fold filter fixture failed\n");
            return 1;
        }
        const auto waterNoAccent = wasserspiegel::search_waters(
            rust::Slice<const wasserspiegel::FfiStationSummary>(waterCatalog),
            rust::Slice<const wasserspiegel::FfiRecentStation>(noWaterFavorites),
            "mul", 7, 5);
        if (!waterNoAccent.results.empty()) {
            std::fprintf(stderr, "water search filtered accents unexpectedly\n");
            return 1;
        }

        const int64_t refreshIntervalMs = 15LL * 60LL * 1000LL;
        const int64_t refreshNowMs = 10'000'000'000LL;
        if (!wasserspiegel::cover_refresh_due(0, refreshNowMs, refreshIntervalMs)
            || wasserspiegel::cover_refresh_due(
                refreshNowMs - refreshIntervalMs + 1, refreshNowMs, refreshIntervalMs)
            || wasserspiegel::cover_refresh_due(1, refreshNowMs, 0)) {
            std::fprintf(stderr, "deterministic cover_refresh_due fixture failed\n");
            return 1;
        }

        auto client = wasserspiegel::new_client(base, "/tmp/ws_smoke_cache");
        const auto count = client->fetch_station_count();
        std::printf("station count: %lld\n", (long long) count);

        auto stations = client->fetch_stations();
        std::printf("stations: %zu\n", (size_t) stations.size());
        if (stations.empty()) {
            std::fprintf(stderr, "no stations returned\n");
            return 1;
        }
        client->store_cached_stations(
            rust::Slice<const wasserspiegel::FfiStationSummary>(stations));
        auto cachedStations = client->load_cached_stations();
        if (cachedStations.size() != stations.size()) {
            std::fprintf(stderr, "station cache round-trip failed\n");
            return 1;
        }

        auto overview = client->fetch_map_overview();
        std::printf("map overview: %zu stations, generated %lld, fetched %lld, cache=%d\n",
                    (size_t) overview.stations.size(),
                    (long long) overview.generated_at_ms,
                    (long long) overview.fetched_at_ms, overview.from_cache);
        if (overview.stations.empty()) {
            std::fprintf(stderr, "no map overview stations returned\n");
            return 1;
        }
        std::printf("first map station: %s (%s) marker=%s\n",
                    overview.stations[0].name.c_str(),
                    overview.stations[0].water.c_str(),
                    overview.stations[0].marker_state.c_str());

        auto cachedOverview = client->load_cached_map_overview();
        std::printf("overview cache reload: from_cache=%d stations=%zu\n",
                    cachedOverview.from_cache, (size_t) cachedOverview.stations.size());

        auto water = client->fetch_water_overview("Rhein");
        std::printf("water overview: %s period=%s unit=%s stations=%zu\n",
                    water.water.c_str(), water.period.c_str(), water.unit.c_str(),
                    (size_t) water.stations.size());
        if (water.water != "RHEIN" || water.period != "P10D" || water.unit != "cm"
            || water.stations.empty()) {
            std::fprintf(stderr, "water overview response is invalid\n");
            return 1;
        }
        client->store_water_overview("Rhein", water);
        auto cachedWater = client->load_cached_water_overview("Rhein");
        if (!cachedWater.from_cache || cachedWater.water != water.water
            || cachedWater.stations.size() != water.stations.size()
            || cachedWater.stations.front().id != water.stations.front().id) {
            std::fprintf(stderr, "water overview cache round-trip failed\n");
            return 1;
        }
        try {
            (void) client->fetch_water_overview("UnknownRiverXYZ");
            std::fprintf(stderr, "unknown water did not return not_found\n");
            return 1;
        } catch (const rust::Error &e) {
            const std::string kind(wasserspiegel::error_kind(std::string(e.what())));
            if (kind != "not_found") {
                std::fprintf(stderr, "unknown water error kind was %s\n", kind.c_str());
                return 1;
            }
        }

        auto nearestMap = wasserspiegel::nearest_map_station(
            rust::Slice<const wasserspiegel::FfiMapStation>(overview.stations), 49.5, 8.5);
        if (!nearestMap.empty()) {
            std::printf("nearest map station: %s (%.1f km)\n",
                        nearestMap[0].name.c_str(), nearestMap[0].distance_km);
        }

        auto nearby = wasserspiegel::nearest_stations(
            rust::Slice<const wasserspiegel::FfiStationSummary>(stations), 49.5, 8.5, 3);
        std::printf("nearby stations: %zu\n", (size_t) nearby.size());
        for (auto &item : nearby) {
            std::printf("  %s / %s: %.1f km\n", item.name.c_str(),
                        item.water.c_str(), item.distance_km);
        }
        const auto now = overview.generated_at_ms;
        std::printf("location policy: fresh=%s allowed=%d newer=%d\n",
                    wasserspiegel::classify_location_fix(now, now, now).c_str(),
                    wasserspiegel::last_known_hint_allowed(now, now) ? 1 : 0,
                    wasserspiegel::hint_is_newer(now, now - 1) ? 1 : 0);

        auto fallback = wasserspiegel::catalog_to_map_stations(
            rust::Slice<const wasserspiegel::FfiStationSummary>(stations));
        std::printf("catalog fallback stations: %zu\n", (size_t) fallback.size());
        std::printf("freshness state: %s\n",
                    wasserspiegel::map_freshness_state(
                        overview.fetched_at_ms,
                        overview.fetched_at_ms, false).c_str());

        auto matches = wasserspiegel::filter_stations(
            rust::Slice<const wasserspiegel::FfiStationSummary>(stations), "MANNHEIM", 5);
        if (matches.empty()) {
            std::fprintf(stderr, "no MANNHEIM match\n");
            return 1;
        }
        const std::string id("rhein-mannheim");
        bool hasRheinMannheim = false;
        for (auto &s : stations) {
            if (std::string(s.id) == id) {
                hasRheinMannheim = true;
                break;
            }
        }
        if (!hasRheinMannheim) {
            std::fprintf(stderr, "rhein-mannheim missing from station catalog\n");
            return 1;
        }
        std::printf("first match: %s / %s\n", matches[0].name.c_str(),
                    matches[0].water.c_str());

        std::string legacyId;
        std::string legacySlug;
        for (auto &s : stations) {
            for (auto &ext : s.external_ids) {
                std::string candidate(ext.id);
                if (wasserspiegel::is_legacy_station_id(candidate)) {
                    legacyId = candidate;
                    legacySlug = std::string(s.id);
                    break;
                }
            }
            if (!legacyId.empty())
                break;
        }
        rust::Vec<wasserspiegel::FfiRecentStation> favorites;
        if (!legacyId.empty()) {
            wasserspiegel::FfiRecentStation legacy;
            legacy.id = legacyId;
            legacy.name = std::string("OLD");
            legacy.water = std::string("RHEIN");
            favorites.push_back(legacy);
        }
        wasserspiegel::FfiRecentStation current;
        current.id = id;
        current.name = std::string(matches[0].name);
        current.water = std::string(matches[0].water);
        favorites.push_back(current);
        auto migrated = wasserspiegel::migrate_favorites(
            rust::Slice<const wasserspiegel::FfiRecentStation>(favorites),
            rust::Slice<const wasserspiegel::FfiStationSummary>(stations), true, true);
        std::printf("favorite migration: %zu favorites, applied=%d pending=%d\n",
                    (size_t) migrated.favorites.size(), migrated.catalog_applied,
                    migrated.has_pending_legacy);
        if (!migrated.catalog_applied || migrated.has_pending_legacy) {
            std::fprintf(stderr, "favorite migration state is invalid\n");
            return 1;
        }
        if (!legacyId.empty()) {
            if (migrated.favorites.empty()
                || std::string(migrated.favorites[0].id) != legacySlug) {
                std::fprintf(stderr, "legacy favorite did not resolve to %s\n",
                             legacySlug.c_str());
                return 1;
            }
            auto resolvedLegacy = wasserspiegel::resolve_legacy_station_id(
                legacyId,
                rust::Slice<const wasserspiegel::FfiStationSummary>(stations), true);
            if (resolvedLegacy.empty()
                || std::string(resolvedLegacy[0].id) != legacySlug) {
                std::fprintf(stderr, "legacy station resolution failed\n");
                return 1;
            }
        }
        bool currentInMigrated = false;
        for (auto &item : migrated.favorites) {
            if (std::string(item.id) == id) {
                currentInMigrated = true;
                break;
            }
        }
        if (!currentInMigrated) {
            std::fprintf(stderr, "current favorite missing after migration\n");
            return 1;
        }
        rust::Vec<wasserspiegel::FfiRecentStation> last;
        last.push_back(current);
        rust::Vec<wasserspiegel::FfiRecentStation> emptyList;
        auto quickAccess = wasserspiegel::merge_quick_access(
            rust::Slice<const wasserspiegel::FfiRecentStation>(last),
            rust::Slice<const wasserspiegel::FfiRecentStation>(emptyList),
            rust::Slice<const wasserspiegel::FfiRecentStation>(favorites), 3);
        if (quickAccess.empty() || std::string(quickAccess[0].id) != id) {
            std::fprintf(stderr, "quick access merge lost last station\n");
            return 1;
        }
        std::printf("quick access merge: %zu entries (first=%s)\n",
                    (size_t) quickAccess.size(), quickAccess[0].id.c_str());
        if (quickAccess.size() != 1) {
            std::fprintf(stderr, "quick access merge did not deduplicate case variants\n");
            return 1;
        }
        const bool isFavoriteValid = wasserspiegel::is_valid_station_id(id);
        const bool isFavoriteInvalid = wasserspiegel::is_valid_station_id("bad/id");
        if (!isFavoriteValid || isFavoriteInvalid) {
            std::fprintf(stderr, "station id validation helper failed\n");
            return 1;
        }

        auto m = client->fetch_station(id);
        client->store_cached_station(m, 1);
        std::printf("%s (%s): %.0f %s, measured %lld, 1d %+.1f, 3d %+.1f, 7d %+.1f, %zu pts, "
                    "%zu characteristics, nav %s/%s, upstream=%s downstream=%s\n",
                    m.station_name.c_str(), m.water.c_str(), m.current_level,
                    m.unit.c_str(), (long long) m.measured_at_ms, m.change_1day,
                    m.change_3day, m.change_7day, (size_t) m.history.size(),
                    (size_t) m.characteristics.size(),
                    m.navigation_state.state_mnw_mhw.c_str(),
                    m.navigation_state.state_nsw_hsw.c_str(),
                    m.upstream_same_water_station_id.c_str(),
                    m.downstream_same_water_station_id.c_str());
        if (m.upstream_same_water_station_id.empty()
            || m.downstream_same_water_station_id.empty()
            || !wasserspiegel::is_valid_station_id(m.upstream_same_water_station_id)
            || !wasserspiegel::is_valid_station_id(m.downstream_same_water_station_id)) {
            std::fprintf(stderr,
                         "rhein-mannheim main-flow navigation links missing or invalid\n");
            return 1;
        }

        if (m.characteristics.empty()) {
            std::fprintf(stderr, "no characteristics returned for %s\n", id.c_str());
            return 1;
        }
        bool hasMnw = false;
        bool hasMhw = false;
        for (const auto &c : m.characteristics) {
            if (c.shortname == "MNW") hasMnw = true;
            if (c.shortname == "MHW") hasMhw = true;
            if (!std::isfinite(c.value) || c.shortname.empty()) {
                std::fprintf(stderr, "invalid characteristic entry\n");
                return 1;
            }
        }
        if (!hasMnw || !hasMhw) {
            std::fprintf(stderr, "Mannheim MNW/MHW characteristics missing\n");
            return 1;
        }
        const auto validState = [](const std::string &state) {
            return state == "low" || state == "normal" || state == "high"
                || state == "unknown";
        };
        if (!validState(std::string(m.navigation_state.state_mnw_mhw))
            || !validState(std::string(m.navigation_state.state_nsw_hsw))) {
            std::fprintf(stderr, "invalid navigation state\n");
            return 1;
        }

        auto sliced = wasserspiegel::slice_series(
            rust::Slice<const wasserspiegel::FfiMeasurementPoint>(m.history), 24, 200);
        auto range = wasserspiegel::series_range(
            rust::Slice<const wasserspiegel::FfiMeasurementPoint>(sliced));
        std::printf("24h slice: %zu pts, min %.1f max %.1f\n",
                    (size_t) sliced.size(), range.min, range.max);

        auto chart = wasserspiegel::station_chart_window(
            rust::Slice<const wasserspiegel::FfiMeasurementPoint>(sliced),
            range.min, range.max, "cm",
            rust::Slice<const wasserspiegel::FfiCharacteristic>(m.characteristics));
        std::printf("chart window: valid=%d min=%.1f max=%.1f thresholds=%zu\n",
                    chart.has_window, chart.min, chart.max,
                    (size_t) chart.thresholds.size());
        if (!chart.has_window || !std::isfinite(chart.min) || !std::isfinite(chart.max)
            || chart.min >= chart.max) {
            std::fprintf(stderr, "chart window helper returned an invalid window\n");
            return 1;
        }

        auto cached = client->load_cached_station(id);
        std::printf("cache reload: from_cache=%d level=%.0f characteristics=%zu nav=%s/%s\n",
                    cached.from_cache, cached.current_level,
                    (size_t) cached.characteristics.size(),
                    cached.navigation_state.state_mnw_mhw.c_str(),
                    cached.navigation_state.state_nsw_hsw.c_str());
        if (cached.characteristics.size() != m.characteristics.size()) {
            std::fprintf(stderr, "cached characteristics did not round-trip\n");
            return 1;
        }
        if (std::string(cached.upstream_same_water_station_id)
                != std::string(m.upstream_same_water_station_id)
            || std::string(cached.downstream_same_water_station_id)
                != std::string(m.downstream_same_water_station_id)) {
            std::fprintf(stderr, "cached navigation links did not round-trip\n");
            return 1;
        }

        auto endpoint = client->fetch_station("rhein-konstanz-rhein");
        std::printf("endpoint %s: upstream=%s downstream=%s\n",
                    endpoint.station_name.c_str(),
                    endpoint.upstream_same_water_station_id.c_str(),
                    endpoint.downstream_same_water_station_id.c_str());
        if (!endpoint.upstream_same_water_station_id.empty()
            || endpoint.downstream_same_water_station_id.empty()
            || !wasserspiegel::is_valid_station_id(
                endpoint.downstream_same_water_station_id)) {
            std::fprintf(stderr,
                         "rhein-konstanz-rhein endpoint navigation links invalid\n");
            return 1;
        }
        return 0;
    } catch (const rust::Error &e) {
        std::fprintf(stderr, "rust error [%s]: %s\n",
                     wasserspiegel::error_kind(std::string(e.what())).c_str(),
                     wasserspiegel::error_message(std::string(e.what())).c_str());
        return 1;
    } catch (const std::exception &e) {
        std::fprintf(stderr, "error: %s\n", e.what());
        return 1;
    }
}
