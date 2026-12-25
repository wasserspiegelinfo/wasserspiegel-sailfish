#!/usr/bin/env python3
"""Build the bundled offline Germany/river/city/station map data from Natural Earth,
OpenStreetMap and the public station catalog.

Natural Earth vector data is public domain (https://www.naturalearthdata.com/).
This script is a manual maintenance/derivation tool; it is not run during the
normal qmake build and the generated JSON is committed in the repo.
"""

import argparse
import datetime
import json
import tempfile
import urllib.parse
import urllib.request
from pathlib import Path

NATURAL_EARTH_BASE = (
    "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/"
)
COUNTRIES_URL = NATURAL_EARTH_BASE + "ne_10m_admin_0_countries.geojson"
RIVERS_URL = NATURAL_EARTH_BASE + "ne_10m_rivers_lake_centerlines.geojson"
PLACES_URL = NATURAL_EARTH_BASE + "ne_10m_populated_places.geojson"
OSM_RIVERS_URL = "https://overpass-api.de/api/interpreter"
STATIONS_URL = "https://api.wasserspiegel.info/api/v1/stations"
OSM_RIVER_NAMES = (
    "Neckar|Saar|Saale|Havel|Spree|Lahn|Ruhr|Fulda|Werra|Eder|Diemel|Hunte|"
    "Aller|Leine|Eider|Trave|Warnow|Peene|Treene|Wümme|Stör|Ohre|Ilmenau|"
    "Oste|Jade|Hase|Nahe|Lippe|Sieg|Wupper|Unstrut|Mulde|Altmühl|Lech|Isar|"
    "Regen|Naab"
)
BBOX = {"min_lon": 5.65, "min_lat": 47.1, "max_lon": 15.2, "max_lat": 55.15}
SIMPLIFY_EPS_DEG = 0.02


def download(url: str, target: Path) -> None:
    if target.exists():
        return
    print(f"downloading {url}")
    urllib.request.urlretrieve(url, target)


def fetch_stations(target: Path) -> None:
    if target.exists():
        return
    print("downloading station catalog metadata from wasserspiegel-api")
    stations = []
    offset = 0
    limit = 200
    while True:
        url = f"{STATIONS_URL}?limit={limit}&offset={offset}"
        request = urllib.request.Request(
            url, headers={"User-Agent": "wasserspiegel-app-dev/1.0", "Accept": "application/json"}
        )
        with urllib.request.urlopen(request, timeout=60) as response:
            payload = json.loads(response.read())
        page = payload.get("stations", [])
        stations.extend(page)
        total = payload.get("pagination", {}).get("total", 0)
        offset += len(page)
        if not page or offset >= total:
            break
    target.write_text(json.dumps({"stations": stations}))


def download_osm_rivers(target: Path) -> None:
    if target.exists():
        return
    query = (
        '[out:json][timeout:120];'
        f'relation["waterway"="river"]["name"~"^({OSM_RIVER_NAMES})$"]'
        "(46.8,5.4,55.6,15.6);out geom;"
    )
    data = urllib.parse.urlencode({"data": query}).encode()
    request = urllib.request.Request(
        OSM_RIVERS_URL,
        data=data,
        headers={
            "User-Agent": "wasserspiegel-app-dev/1.0",
            "Accept": "application/json",
            "Content-Type": "application/x-www-form-urlencoded",
        },
    )
    print("downloading OpenStreetMap river relations via Overpass")
    with urllib.request.urlopen(request, timeout=180) as response:
        target.write_bytes(response.read())


def simplify(points, eps):
    if len(points) < 3:
        return points

    def recurse(pts):
        if len(pts) < 3:
            return pts
        a, b = pts[0], pts[-1]
        dx, dy = b[0] - a[0], b[1] - a[1]
        den = dx * dx + dy * dy
        max_d2 = -1.0
        index = 0
        for i in range(1, len(pts) - 1):
            x, y = pts[i]
            if den == 0:
                d2 = (x - a[0]) ** 2 + (y - a[1]) ** 2
            else:
                t = max(0.0, min(1.0, ((x - a[0]) * dx + (y - a[1]) * dy) / den))
                px, py = a[0] + t * dx, a[1] + t * dy
                d2 = (x - px) ** 2 + (y - py) ** 2
            if d2 > max_d2:
                max_d2 = d2
                index = i
        if max_d2 > eps * eps:
            left = recurse(pts[: index + 1])
            right = recurse(pts[index:])
            return left[:-1] + right
        return [a, b]

    return recurse(points)


def point_in_bbox(point):
    lon, lat = point[:2]
    return (
        BBOX["min_lon"] <= lon <= BBOX["max_lon"]
        and BBOX["min_lat"] <= lat <= BBOX["max_lat"]
    )


def round_ring(points):
    return [[round(x, 4), round(y, 4)] for x, y in points]


def merge_consecutive(lines):
    """Join consecutive member ways that share endpoints before simplification."""
    def same(a, b):
        return abs(a[0] - b[0]) < 1e-7 and abs(a[1] - b[1]) < 1e-7

    merged = []
    current = []
    for line in lines:
        if len(line) < 2:
            continue
        if not current:
            current = list(line)
            continue
        if same(current[-1], line[0]):
            current.extend(line[1:])
        elif same(current[-1], line[-1]):
            current.extend(list(reversed(line))[1:])
        elif same(current[0], line[-1]):
            current = list(line[:-1]) + current
        elif same(current[0], line[0]):
            current = list(reversed(line))[:-1] + current
        else:
            merged.append(current)
            current = list(line)
    if current:
        merged.append(current)
    return merged


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--countries", type=Path)
    parser.add_argument("--rivers", type=Path)
    parser.add_argument("--places", type=Path)
    parser.add_argument("--osm-rivers", type=Path)
    parser.add_argument("--stations", type=Path)
    parser.add_argument(
        "--out",
        type=Path,
        default=Path(__file__).resolve().parent.parent / "qml/data/germany-map.json",
    )
    args = parser.parse_args()

    with tempfile.TemporaryDirectory() as tmp:
        tmpdir = Path(tmp)
        countries_path = args.countries or (tmpdir / "countries.geojson")
        rivers_path = args.rivers or (tmpdir / "rivers.geojson")
        places_path = args.places or (tmpdir / "places.geojson")
        osm_rivers_path = args.osm_rivers or (tmpdir / "osm_rivers.json")
        stations_path = args.stations or (tmpdir / "stations.json")
        download(COUNTRIES_URL, countries_path)
        download(RIVERS_URL, rivers_path)
        download(PLACES_URL, places_path)
        download_osm_rivers(osm_rivers_path)
        fetch_stations(stations_path)
        countries = json.loads(countries_path.read_text(encoding="utf-8"))
        rivers = json.loads(rivers_path.read_text(encoding="utf-8"))
        places = json.loads(places_path.read_text(encoding="utf-8"))
        osm_rivers = json.loads(osm_rivers_path.read_text(encoding="utf-8"))
        station_payload = json.loads(stations_path.read_text(encoding="utf-8"))

    germany = next(
        f for f in countries["features"] if f["properties"].get("ISO_A3") == "DEU"
    )
    outline = []
    for polygon in germany["geometry"]["coordinates"]:
        ring = simplify(polygon[0], SIMPLIFY_EPS_DEG)
        if len(ring) >= 3:
            outline.append(round_ring(ring))

    def add_river_line(groups, name, line):
        if not any(point_in_bbox(point) for point in line):
            return
        simplified = simplify(line, SIMPLIFY_EPS_DEG)
        rounded = round_ring(simplified)
        distinct = []
        for point in rounded:
            if not distinct or point != distinct[-1]:
                distinct.append(point)
        if len(distinct) >= 2:
            groups.setdefault(name, []).append(distinct)

    river_groups = {}
    natural_earth_aliases = {"Rhin": "Rhein", "Rhine": "Rhein"}
    for feature in rivers["features"]:
        geometry = feature.get("geometry")
        if not geometry:
            continue
        properties = feature.get("properties") or {}
        name = properties.get("name") or ""
        name = natural_earth_aliases.get(name, name)
        if geometry["type"] == "LineString":
            lines = [geometry["coordinates"]]
        elif geometry["type"] == "MultiLineString":
            lines = geometry["coordinates"]
        else:
            continue
        for line in lines:
            add_river_line(river_groups, name, line)

    # Add missing German rivers from OpenStreetMap waterway relations.
    by_name = {}
    for relation in osm_rivers.get("elements", []):
        name = relation.get("tags", {}).get("name")
        if not name:
            continue
        by_name.setdefault(name, []).append(relation)
    for name, relations in by_name.items():
        relation = max(
            relations,
            key=lambda r: sum(
                len(member.get("geometry") or []) for member in r.get("members", [])
            ),
        )
        member_lines = []
        for member in relation.get("members", []):
            if member.get("role") not in ("main_stream", ""):
                continue
            geometry = member.get("geometry") or []
            if len(geometry) < 2:
                continue
            member_lines.append([(point["lon"], point["lat"]) for point in geometry])
        for line in merge_consecutive(member_lines):
            add_river_line(river_groups, name, line)

    river_groups = [
        {"name": name, "lines": lines}
        for name, lines in river_groups.items()
        if lines
    ]

    stations = []
    for station in station_payload.get("stations", []):
        location = station.get("location") or {}
        latitude = location.get("latitude")
        longitude = location.get("longitude")
        if latitude is None or longitude is None:
            continue
        stations.append(
            {
                "id": station.get("id", ""),
                "name": station.get("name", ""),
                "water": station.get("water", ""),
                "km": location.get("km"),
                "latitude": latitude,
                "longitude": longitude,
            }
        )
    stations.sort(key=lambda s: (s["name"].casefold(), s["id"]))

    cities = []
    for feature in places.get("features", []):
        properties = feature.get("properties") or {}
        if properties.get("ISO_A2") != "DE" and properties.get("ADM0_A3") != "DEU":
            continue
        geometry = feature.get("geometry") or {}
        coordinates = geometry.get("coordinates") or []
        if len(coordinates) < 2:
            continue
        name = properties.get("NAME_DE") or properties.get("NAME") or ""
        if not name:
            continue
        cities.append(
            {
                "name": name,
                "latitude": round(float(coordinates[1]), 4),
                "longitude": round(float(coordinates[0]), 4),
                "population": int(properties.get("POP_MAX") or 0),
            }
        )
    cities.sort(key=lambda c: (-c["population"], c["name"].casefold()))

    data = {
        "attribution": (
            "Map geometry derived from Natural Earth public-domain data "
            "(naturalearthdata.com: countries, rivers, populated places), "
            "OpenStreetMap river data (© OpenStreetMap contributors, ODbL), "
            "and a PEGELONLINE station catalog location snapshot."
        ),
        "generated_at": datetime.date.today().isoformat(),
        "bbox": BBOX,
        "outline": outline,
        "rivers": river_groups,
        "cities": cities,
        "stations": stations,
    }
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(data, separators=(",", ":")) + "\n")
    river_lines = sum(len(group["lines"]) for group in river_groups)
    vertices = (
        sum(len(r) for r in outline)
        + sum(len(line) for group in river_groups for line in group["lines"])
    )
    print(
        f"wrote {args.out}: {len(outline)} outline rings, "
        f"{len(river_groups)} rivers / {river_lines} lines, "
        f"{vertices} vertices, {len(cities)} cities, "
        f"{len(stations)} stations, {args.out.stat().st_size} bytes"
    )


if __name__ == "__main__":
    main()
