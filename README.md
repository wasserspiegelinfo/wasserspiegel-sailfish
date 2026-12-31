# Wasserspiegel - Sailfish OS water level dashboard

Shows the current water level, trend deltas (24 h / 3 d / 7 d), a contextual
level graph, gauge staff, reference values, and server navigation states for
a PEGELONLINE measurement station (e.g. Mannheim / Rhein) on an offline map
landing page, plus an active cover with the current reading. Works offline
from cache; the last selected station and favorite stations are remembered
locally.

Data comes from the public wasserspiegel API at
`https://api.wasserspiegel.info` (source: `../wasserspiegel-api`). Public
reads need no token: `GET /api/v1/stations` returns the paginated station
catalog (slug IDs, nested nullable location, `external_ids`) and
`GET /api/v1/stations/{id}/summary?period=P10D` returns the latest reading,
1d/3d/7d trends, observation history, gauge characteristics
(`characteristic_values`), and server-computed `navigation_state`.
`GET /api/v1/waters/{water}/overview?period=P10D` returns one compact
overview for a single waterway, with active stations ordered from origin to
mouth.

## Architecture

- `rust/` - **wasserspiegel-core**: everything non-UI lives in Rust
  (ureq + rustls HTTPS client, serde models, JSON file cache scoped per API
  base, graph slicing/downsampling, shared gauge-height classifier, and
  contextual chart-window helper). Exposed to C++ via a `cxx` bridge; the
  generated header lands in `rust/include/` at build time.
- `src/` - thin C++ glue: `AppController` (QObject) runs blocking bridge
  calls on `QtConcurrent` workers, exposes QML properties and persists
  settings / last station via QSettings.
- `qml/` - Silica UI: map landing page (`MapPage.qml` + `components/MapView.qml`),
  offline Germany/river geometry (`data/germany-map.json`), dashboard with
  Canvas trend graph, `components/GaugeStaff.qml`, grouped reference values,
  inline legend, river view (`RiverPage.qml`), station picker (client-side
  search), settings page, active cover. `scripts/build_map_geometry.py`
  regenerates the bundled Natural Earth + OpenStreetMap geometry manually
  (not run by qmake).

## Getting started

### 1. Prerequisites (host)

- [Sailfish OS SDK](https://sailfishos.org/develop/) (`sfdk` on your PATH;
  the installer does not add it automatically):

  ```sh
  export PATH="${HOME}/SailfishOS/bin:$PATH"   # add to ~/.zshrc / ~/.bashrc
  ```
- [Task](https://taskfile.dev) 3.x (`task` binary) - optional but handy
- Network access; secrets in `.envrc` (untracked). Copy `env.example` or
  just create it - both the build and `task deploy` read from here:

  ```sh
  # source this in every shell (or `direnv allow .`)
  export WASSERSPIEGEL_API="https://api.wasserspiegel.info"  # optional override
  export JOLLA_SSH_PASSWORD="..."                  # phone developer password
                                                    # (Developer tools -> Remote connection)
  ```

  `WASSERSPIEGEL_API` is optional: the app builds with
  `https://api.wasserspiegel.info` as its default and exposes a URL-only
  override in Settings. There is no API token; public read endpoints are
  unauthenticated.

  ```sh
  source .envrc    # or: direnv allow .
  ```

Before the first build, point sfdk at the installed SDK target:

```sh
sfdk config --global target=SailfishOS-5.1.0.11-aarch64   # pick your SDK version
```

### 2. Install Rust into the SDK build engine (once per SDK)

`sfdk build` compiles inside the SDK build engine (a container), so the
Rust toolchain must live there - a host toolchain is not enough.

```sh
task engine:setup
```

This (via `rust/engine-setup.sh`) installs, inside the engine:

- rustup as the `mersdk` user with the **i686** host toolchain (the engine
  is 32-bit) and the `aarch64-unknown-linux-gnu` target
- host `gcc-c++` (needed by the `link-cplusplus` build script)
- cross-toolchain wrappers adding the correct `--sysroot` and `as`/`ld`
  (the SDK's `aarch64-meego-linux-gnu-g++` ships no usable default sysroot)
- forwards `WASSERSPIEGEL_API` from the host into the build engine
  (`sfdk engine set environment.forward=...`), so qmake can bake it in as
  the compile-time default API URL

Re-run `task engine:setup` (it is idempotent) if you ever reset the engine.
After pulling the migration that removed `WASSERSPIEGEL_TOKEN` forwarding,
re-run `task engine:setup` once (or run
`sfdk engine set environment.forward=WASSERSPIEGEL_API`) on existing SDK
engines so stale forwarded variables are cleared.

> Why not plain `su`/`sudo` + rustup? The engine's root password is locked
> (`su` fails for any password), but `sudo` is passwordless for `mersdk`.
> rustup must be installed as `mersdk` - its home is host-mapped, so sb2
> can see the toolchain - and as the i686 host, since the engine has a
> 32-bit userspace.

### 3. Build the Rust core (dependencies) for aarch64

The Rust staticlib is cross-compiled **in the engine**, because the SDK
cross toolchain (and its sysroot) only exist there. cargo must run *outside*
sb2 (sb2 hangs host tools), so this is a dedicated step:

```sh
task engine:rust
```

This (via `rust/engine-build.sh`) stages `rust/` into the engine, runs
`cargo build --release --target aarch64-unknown-linux-gnu` with the
cross-toolchain wrappers, and copies the result back:

- `rust/target/aarch64-unknown-linux-gnu/release/libwasserspiegel_core.a`
- `rust/include/` (the cxx bridge headers)

The qmake step links these prebuilt artifacts - cargo is intentionally
**not** invoked from qmake (it cannot run under sb2).

### 4. Sanity-check the Rust core (host, no SDK needed)

```sh
task test        # unit + fixture tests
task test:all    # + live API tests + host C++ bridge smoke test (needs .envrc)
```

### 5. Build the RPM

With `.envrc` sourced (so `WASSERSPIEGEL_API`, if set, gets baked in as the
build-time default - optional, the URL is also configurable at runtime in
Settings):

```sh
direnv allow .        # or: source .envrc
task build            # = task engine:rust + sfdk build --prepare
```

Output lands in `RPMS/harbour-wasserspiegel-*.rpm`.

Notes:

- **`--prepare` is required.** `sfdk build` without `--prepare` reuses a
  stale source snapshot from the shadow build, so your QML/C++ changes are
  silently ignored - the classic "it still shows the old UI" gotcha.
  `--prepare` needs a clean git tree, so **commit your changes first**.
- The default API URL is `https://api.wasserspiegel.info` when
  `WASSERSPIEGEL_API` is unset. A custom URL override is stored in Settings
  only when it differs from the compiled default; saving an empty value
  resets to the default. No token is needed or stored.
- `task build` re-runs the Rust cross-build every time; to iterate only on
  the C++/QML side use `sfdk build --prepare` directly (the prebuilt `.a`
  is already there).

### 6. Prepare the phone

1. Settings -> Developer tools -> enable **Developer mode** and
   **Remote connection (SSH)**; set a password and note the IP shown
   (e.g. `192.168.2.15`). The SSH user is `defaultuser` on Sailfish OS
   4.4+ (older releases use `nemo`).
2. Put that developer password in `.envrc` as `JOLLA_SSH_PASSWORD`
   (see step 1) - `task deploy` uses it to run `devel-su`.
3. Make sure the phone and your host are on the same network (or use USB
   networking).

### 7. Install and run

```sh
source .envrc                        # needed for JOLLA_SSH_PASSWORD
task deploy                          # uses the default DEVICE from Taskfile.yml
task deploy DEVICE=nemo@10.0.0.2     # one-off override
```

which is equivalent to:

```sh
scp RPMS/harbour-wasserspiegel-*.rpm defaultuser@192.168.2.15:/tmp/wasserspiegel.rpm
ssh defaultuser@192.168.2.15 "echo '$JOLLA_SSH_PASSWORD' | devel-su pkcon install-local -y /tmp/wasserspiegel.rpm"
```

(The RPM is staged in `/tmp/` on the phone, so the user's home dir doesn't
matter - `defaultuser` vs `nemo`. `pkcon install-local` reinstalls the same
version, so re-deploying after a rebuild works.)

Re-running the same command upgrades the installed package (same version,
new build). Then launch **Wasserspiegel** from the app grid.

### 8. First run and map landing page

1. The app works out of the box against `https://api.wasserspiegel.info`
   with no token configuration. Optionally open Settings to override the
   API URL and tap **Save & test**; leave the field empty to reset to the
   default. A changed normalized base invalidates in-flight station requests
   and clears server-scoped map/dashboard context before reloading; retesting
   the same normalized base keeps displayed context.
2. The app opens on the **map landing page** (Germany overview, no demo
   data). Bundled station locations from `germany-map.json` render neutral
   markers immediately on first launch while the API loads, so the map is
   not empty. It loads `GET /api/v1/map/overview?period=P90D` as one
   gzip-aware request, shows cached overview data immediately (1-hour
   freshness window, refresh on page/app activation or **Refresh map**),
   and falls back to cached station-catalog or bundled station markers
   with neutral status plus a notice if the overview endpoint is unavailable
   (for example on an older server before API v0.2.0). Overview requests use
   the client's bounded timeouts (15 s connect / 30 s global); timeout or
   network failures clear loading and keep cached/fallback data with retry.
3. Tap a marker to preview a station card (latest level, 24 h delta,
   trend/reference/90-day range statuses, measurement time, stale/no-data
   state) without changing recents. **Open details** commits the station and
   opens the existing dashboard. Recent stations appear first in the
   quick-access strip (primary tap opens dashboard, locate centers the station
   when it has coordinates), followed by favorite stations filling remaining
   slots up to the cap of three; suggestions from the bundled location
   snapshot appear only when there are no saved, recent, or favorite
   stations. Unavailable favorites remain stored as dimmed/removable chips.
   **Favorites** in the pull-down menu lists every favorite, opens the
   dashboard on tap when available, removes favorites in place, and locates
   favorites with finite map coordinates. Star buttons on the map preview
   card, dashboard header, and picker rows toggle favorites locally
   (`stations/favorites` in settings); legacy UUID favorites migrate like
   saved/recent stations. Favorites stay usable offline from stored/cached or
   bundled metadata; a missing slug favorite is marked unavailable only after
   a successful non-empty network catalog fetch, remains removable, and
   resets to available after restart or offline/fetch failure until the next
   successful catalog fetch. **Nearest to map center** finds the
   closest geolocated station to the current map center using cached
   coordinates without starting device location acquisition.
4. **Nearby stations (GPS)** is an explicit one-shot lookup started from the
   map bottom-left GPS button, the matching GPS icon beside the station
   picker search field, or the picker pull-down menu. The app
   requests one fix using an app-owned 15 s attempt deadline; if the first
   attempt expires without a fresh fix it automatically retries once with a
   fresh position source while preserving any recent hint/results, then
   applies hint-ended/timeout guidance after the final deadline (a hint with
   no ranked results skips retry when station metadata already settled and
   reports catalog-unavailable; a hint still waiting on metadata can keep
   waiting or resolve to catalog-unavailable). A recent last-known fix (at
   most 5 minutes old) may appear as an immediate hint while a fresh fix is
   requested. Results show up to three distinct nearest stations with
   kilometres from your location; on the map, status/hint text and the list
   share one panel with a refresh icon and close button. Tapping a row
   centers and previews it (Open details commits), while a picker row commits
   and opens the dashboard. A fix outside Germany keeps the ranked list usable with a
   notice instead of drawing an off-map marker. Locating/refining/waiting
   states have a visible Cancel; permission denial/revocation, disabled or
   unavailable Positioning, timeout, and missing station metadata show
   in-app Sailfish Settings/retry guidance without blocking manual search or
   map-center nearest. The app itself starts no GPS lookup on launch or in
   the background, stops acquisition on cancel/page exit/backgrounding, and
   never saves, logs, or transmits raw coordinates; the system GeoClue /
   Positioning provider may keep its own last-fix cache outside the app.
   Sailfish Settings > Apps > Wasserspiegel shows the Positioning permission
   declared by `Permissions=Internet;Location`.
5. Search reuses the existing picker (search by name or river, e.g.
   `mannheim rhein` - note there is both MANNHEIM / NECKAR and MANNHEIM /
   RHEIN); selecting a station there commits it and opens the dashboard.
   The full catalog is fetched across `/api/v1/stations` pages and cached;
   the picker refreshes a cached catalog older than 24 hours in the
   background. Picker rows have a star button to favorite/unfavorite without
   selecting or closing the picker. Nearby ranking works offline from cached
   catalog or bundled locations when available.
6. Pull down on the map and choose **Search water** (next to **Search
   stations**) to find a river/water by name and open River view without
   locating a station on the map. Water names are derived from the distinct
   non-empty trimmed `water` field of the cached station catalog (no new API
   endpoint), preserving exact catalog spelling. With fewer than two trimmed
   characters the page shows a compact **Suggested waters** list capped at
   five total: favorite-station waters first (favorite station IDs resolved
   against the catalog in favorite order, absent favorites skipped, repeated
   exact names deduped without merging case-distinct spellings) followed by
   seeded random catalog waters, so cold start without favorites still shows
   options. At two or more trimmed characters results filter locally by
   Unicode case-folded substring (`strasse` matches `Straße`; case folding
   only, not accent folding) in alphabetical order. Filtering itself makes no
   network request or retry; the catalog is cache-first with background
   refresh when stale, so an offline cached catalog remains searchable, and
   page-local loading/error/retry and no-match states are shown with a
   pull-down **Reload water list**. Selecting a water pushes **River view**
   for that exact name without changing the selected station, recents,
   favorites, quick access, or cover. Back returns to the search page with
   its query/seed/results preserved, then to the preserved map state
   (Map -> Search water -> River view -> station dashboard Back walks
   Dashboard -> River view -> Search water -> Map); if the API base changes
   while the search page is covered, its query/seed are preserved and only
   the new base's catalog is used.
7. The dashboard shows the current level in a split hero with stacked
   24 h / 3 d / 7 d deltas (the dashboard and active cover append `above NN`
   only when the summary reports `datum: "normalnull"`, matching the map
   card; gauge or absent datum stays plain `cm`), a contextual trend graph (24 h / 3 d / 10 d)
   with nearby gauge-height threshold lines, a vertical gauge staff, and
   grouped reference values (averages, shipping & flood marks, historical
   extremes) with each API entry's own timespan, valid-from, and occurrence
   metadata. Server-provided navigation states (`state_mnw_mhw`,
   `state_nsw_hsw`) appear as Low/Normal/High/Unknown with non-color symbols;
   cached/offline states are labeled as the last server evaluation. An info
   button next to the inline **Legend & abbreviations** section toggles
   explanations for all displayed acronyms, units, dates, fairway-depth
   values (`TuGLW`/`TuRNW`), and navigation-state/cache semantics, including
   when a station has no characteristics. A star button beside the header
   favorites/unfavorites the selected station. Icon-only left/right arrow
   buttons below the header move to the upstream/downstream station along the
   same river using the API's main-flow same-water links only (never
   cross-water branches); endpoints, older servers, old cached summaries, and
   loading/legacy-pending states disable the affected arrow. Moving reuses
   normal selection (saved last station, recent stations, cover, favorites
   state, quick access) in place, so Back still returns to the preserved map
   viewport/preview, and cached neighbor summaries work offline. Pull down for
   Refresh / Change station / Settings. A centered button labeled with the
   selected river name (for example `NECKAR`) in the navigation row opens the
   selected river without changing the selected station; the dashboard
   header shows only the station name so long station names keep more room.
8. Open **River view** from the map station preview or station dashboard via
   the button labeled with the river name (preview/station titles show only
   the station name) to see all displayable active stations on that river
   ordered from origin to mouth (stations with negative river kilometers and
   no latest metric are omitted; valid negative-km gauges with readings stay
   listed; a filtered-empty river shows `No stations to display`),
   with a vertical river spine and trend-status-colored station circles,
   current level/datum, API 24 h trend (`trend.p1d`, latest minus the prior
   UTC day mean) labeled `24 h trend`, a header trend-status tally (with
   trend/level/range statuses also available in row accessibility
   descriptions), and generated time/freshness kept distinct from station
   measurement timestamps. The view is cache-first per API base and exact
   requested water, refreshes only when missing/stale after one hour, and
   has both a visible header refresh button and pull-down Refresh to force a
   fetch. It shows page-local loading/empty/no-active-stations/not-found/
   config/error states, preserves cached rows on failed refresh with a
   cached/offline notice, and never fetches station summaries until a row is
   opened. Selecting a row commits the station through the normal selection
   flow (updating saved/recents/favorites/quick access/cover): from the map
   it pushes the dashboard so Back returns to River view; from a dashboard
   it pops back to that dashboard updated in place. Each River page restores
   its own requested river when reactivated, while hidden pages ignore app
   foreground resume events.
9. Add the app to the ambience/home screen cover to see the level at a
   glance. While the cover is active, a Sailfish `Nemo.KeepAlive`
   `BackgroundJob` schedules the selected station's summary refresh in
   15-minute system-aligned slots (nominal ~96 slots/day; slots skip when
   fresh data is already present, and stale cover-activation refreshes plus
   the manual sync action can add requests). The job is disabled while the
   app is foreground, the cover is inactive, no station is selected,
   configuration needs attention, or legacy migration is pending. Returning
   to a stale cover activates an immediate refresh when data is missing or at
   least 15 minutes old; a failed/timed-out refresh keeps the last reading and
   cache, retries on the next due slot while configuration remains usable (or
   a later stale cover activation), and retains the existing `offline` label
   rule. The cover sync button still
   refreshes manually without opening the app, and no additional Sailjail
   permissions are required.
10. Map geometry and a static PEGELONLINE station-location snapshot are
   bundled from Natural Earth public-domain data
   (`naturalearthdata.com`, including populated places for subtle city
   orientation labels and river names shown when zoomed in),
   OpenStreetMap river data (`© OpenStreetMap contributors`, ODbL,
   simplified), and the station catalog - no online tiles and no
   `QtLocation` or QML `QtPositioning` dependency. The C++ controller uses
   `QGeoPositionInfoSource` (`QT += positioning` / allowed
   `pkgconfig(Qt5Positioning)`), with only the `Location` Sailjail
   permission. Shippability claims, colored river segments and map
   filters/layers are out of scope for this iteration.
11. The live combined service still reports v0.3.0 via `/healthz`, but newer
   additive fields are deployed (unified `datum`/Normalnull and main-flow
   navigation links; for example `rhein-mannheim` reports upstream
   `rhein-speyer` and downstream `rhein-worms`). Check the response fields,
   not the `/healthz` version string. The app tolerates absent/null `datum`
   (standard `cm` label) and shows a Normalnull qualifier only when
   `datum: "normalnull"` is present; older servers without navigation fields
   simply keep the arrow buttons disabled.

### Upgrading from the old API

- Station IDs changed from PegelOnline UUIDs to backend slugs (e.g.
  `rhein-mannheim`). On first start after upgrading, the app resolves a
  saved UUID through the catalog's `external_ids` and migrates the saved
  station and recent entries automatically; if no match exists it clears
  the selection and asks you to pick a station. While a legacy ID is
  pending it is never sent to the summary endpoint.
- Legacy `api/base` and `api/token` settings are removed; any custom old
  API URL override must be re-entered if needed. Old Spin cache files are
  ignored and cleaned up; dashboard and catalog cache move to a `v2`
  cache format.
- If the station summary reports a genuine `station not found`, the
  saved selection is cleared. A wrong base URL (including a `route not
  found` 404) is shown as a configuration error and does not clear the
  selection.
- Rollback: the previous app build needs the legacy Spin backend and old
  URL/token reconfigured; the migrated app deletes `api/token` and old
  cache files, so rollback is only practical while the Spin deployment is
  still available.

### Updating & logs

```sh
task build && task deploy
```

The app ships its own log viewer: pull down on the dashboard and tap
**Logs** (shows the in-memory ring buffer: QML errors, network activity,
etc., with refresh + copy buttons).

To see logs from the host after SSH-ing into the phone:

```sh
ssh defaultuser@192.168.2.15

# system journal (needs the developer password):
devel-su journalctl -b --no-pager | grep -i wasserspiegel
devel-su journalctl -b -f | grep -i wasserspiegel     # live tail

# user journal (no password, but apps sandboxed by sailjail often log
# to the system journal instead):
journalctl --user -b --no-pager | grep -i wasserspiegel
```

A QML/console log file is also appended to the app's Sailjail-writable cache
directory at
`/home/defaultuser/.cache/org.timgluz/harbour-wasserspiegel/debug.log`
(the path follows the configured organization/app identity; it persists
across launches). The in-app Logs page remains the quickest in-app source.

## Taskfile quick reference

| Task | What it does |
| --- | --- |
| `task engine:setup` | one-time build-engine setup (Rust toolchain + env forwarding) |
| `task engine:rust` | cross-compile the Rust core for aarch64 in the engine |
| `task build` | `engine:rust` + `sfdk build --prepare` |
| `task deploy` | scp + `pkcon install-local` (default `defaultuser@192.168.2.15`) |
| `task sign:setup` | configure sfdk for RPM signing (once) |
| `task sign` | build + sign the RPM (`sfdk -c no-fix-version build --prepare --sign`) |
| `task verify` | verify the RPM signature (`rpm -K`) |
| `task release` | local fallback: `sign` + `verify` + checksum (one-shot release build) |
| `task check` | Harbour validator + rpmlint on the final RPM (`sfdk check`) |
| `task test` / `task test:live` / `task smoke` | Rust tests / live API / host bridge smoke |
| `task test:all` | all of the above |
| `task lint` / `task fmt` | clippy + rustfmt on the Rust core |

GitHub releases are built, signed (when the signing secret is configured),
and published from `vX.Y.Z` tags by the **Release** workflow; see
[Releasing](#releasing) below.

Pull requests and pushes to `main` run `.github/workflows/ci.yml`:

- **Rust lint and tests** — `cargo fmt --check`, `cargo clippy -D warnings`,
  and the offline Rust unit/fixture tests.
- **Script and translation syntax** — `bash -n` for CI/engine shell scripts,
  Python compilation checks, and XML parsing of the `.ts` catalogs.
- **Sailfish SDK build and package checks** — cross-compiles the Rust core
  and builds/validates the aarch64 RPM in the pinned Sailfish OS container
  (`mb2` build with the Harbour/rpmlint checks).

Enable the three job checks as required status checks in the `main` branch
protection rules so PRs cannot merge while any check is failing.

## Releasing

### GitHub Actions release (standard)

Prepare the release commit on `main`:

1. Update `rpm/wasserspiegel.spec`: set `Version` (for example `0.12`),
   keep `Release: 1`, and add a `* ... - 0.12-1` entry at the top of
   `%changelog`.
2. Update the version and in-app changelog in `qml/pages/AboutPage.qml` to
   match (for example `0.12.0`). The RPM spec uses the two-part version
   (`0.12`), while tags and the About page use the three-part version
   (`v0.12.0` / `0.12.0`); the workflow normalizes both to `0.12.0`.
3. Merge the changes, then create and push the matching tag:

   ```sh
   git tag -a v0.12.0 -m "Wasserspiegel 0.12.0"
   git push origin v0.12.0
   ```

The tag push triggers `.github/workflows/release.yml`, which:

- validates that the tag matches the spec `Version` (`v0.12.0` <-> `0.12`);
- cross-compiles the Rust core and builds/validates the `aarch64` RPM in the
  pinned Sailfish OS `5.1.0.11` platform SDK container (`mb2` + Harbour
  validator/rpmlint);
- signs the RPM with `HARBOUR_SIGNING_KEY` when configured;
- publishes or updates the GitHub release titled `Wasserspiegel X.Y.Z`,
  with release notes generated from the spec `%changelog` and the
  `harbour-wasserspiegel-*.aarch64.rpm` asset attached (with its SHA-256);
- uploads the RPM as a downloadable workflow artifact.

Manual run against an existing tag:

```sh
# build, sign, and publish/update the GitHub release
gh workflow run release.yml --ref main -f tag=v0.12.0 -f publish=true

# build and upload only the workflow artifact (leave the GitHub release alone)
gh workflow run release.yml --ref main -f tag=v0.12.0 -f publish=false
```

Re-running on an existing release replaces its RPM asset and refreshes the
generated release notes.

#### Signing secret

The workflow signs the RPM using the repository Actions secret
`HARBOUR_SIGNING_KEY`, an ASCII-armored, passphrase-less RSA private key
matching the local `task release` setup. Configure it once:

```sh
gh secret set HARBOUR_SIGNING_KEY < <(gpg --batch --armor --export-secret-keys "Timo Sulg (Harbour signing)")
```

Without the secret the workflow still builds and validates the RPM, but
publishes it unsigned. Signing happens inside the SDK container with
`rpmsign --addsign` and is verified before the artifact is collected.

### Local release fallback

The local signed release flow remains available for offline builds and device
installation. See the
[official docs](https://docs.sailfishos.org/Develop/Apps/Packaging/Signing_Packages)
for details. One-time setup:

```sh
gpg --gen-key                                   # create a signing key (note the name)

task sign:setup SIGNING_USER="Timo Sulg"        # configures sfdk
# optional: custom passphrase file location
task sign:setup SIGNING_USER="Timo Sulg" PASSPHRASE_FILE="$HOME/.config/passphrase.txt"

task sign                                       # build + sign
task verify                                     # rpm -K on the built package
task release                                    # sign + verify + sha256 (one-shot)
```

The first `task verify` may report `digests SIGNATURES NOT OK` until the
key is imported into the rpm keyring:

```sh
gpg --output keyfile.gpg --armor --export "Timo Sulg"
rpm --import keyfile.gpg
```

## Troubleshooting

- **`failed to connect to the docker API at unix:///var/run/docker.sock` /
  sfdk hangs on "Starting the build engine"** - the Docker daemon isn't
  running (sfdk's socket check does not trigger socket activation):

  ```sh
  sudo systemctl start docker   # once; enabled => auto-starts on reboot
  ```

  A hanging sfdk ignores the first `Ctrl+C` (it traps signals for
  engine cleanup) - use `Ctrl+\` or `pkill -9 -f sfdk` from another
  terminal.

- **`su: Authentication failure` in the engine** - the engine's root
  password is locked; use `sfdk engine exec sudo ...` (passwordless for
  `mersdk`) instead of `su`.
- **`libatomic.so.1: cannot open shared object file`** - install the
  engine's `libatomic` package: `sfdk engine exec sudo zypper --non-interactive install libatomic`.
- **`.pro` errors: `libwasserspiegel_core.a not found`** - the Rust core
  wasn't cross-built; run `task engine:rust` (or `task build`).
- **First search shows nothing / spinner** - the full station catalog
  (~788 entries, fetched across `/api/v1/stations` pages at `limit=200`)
  is cached after the first complete fetch; the pull-down "Reload station
  list" retries. Offline installs start from the cache only after the
  first successful fetch. Partial catalog responses are rejected and never
  overwrite a complete cached catalog.
- **Rate-limit / server / route errors** - public `/api/v1` reads are rate
  limited (`429`) and errors use JSON `{"error": "..."}`. A wrong custom
  API URL can return a `route not found` 404; that is reported as a
  configuration/API-URL error and does not clear the selected station.
- **Station missing** - after an upgrade from UUID station IDs or when a
  station disappears, the app clears the invalid selection, closes an open
  dashboard back to the map landing page, and shows a pick-station prompt
  without demo data.
- **Location unavailable or denied** - Positioning may be disabled for
  Wasserspiegel in Sailfish Settings, or the OS launcher may check the
  declared permission at launch after a fresh install/upgrade (a relaunch may
  be needed after changing the permission; verify on device). The app shows
  combined Settings/Retry guidance and keeps manual map/search/map-center
  actions usable. A recent last-known fix can still be shown as a hint when a
  fresh fix times out; no Settings deep-link is attempted because Sailfish
  does not provide a stable one for this flow.
- **Map overview unavailable** - older/custom servers without
  `/api/v1/map/overview` (needs API >= v0.2.0) show a scoped notice and
  cached catalog markers with neutral status; this does not toggle the
  global configuration banner. A wrong API URL is still reported as a
  configuration error and does not clear the selected station.
- **App not in the app grid after install** - run
  `ssh ... "devel-su pkcon install-local -y /tmp/wasserspiegel.rpm"`
  again and watch for errors; a stale older version may need
  `devel-su pkcon remove wasserspiegel` first.

## API quirks handled by the client

- `GET /api/v1/map/overview?period=P90D` returns one compact overview
  payload (~788 stations, gzip ~85 KB on the wire / ~398 KB decoded live)
  with latest, trends, stats, and `trend_status`/`level_status`/`range_status`.
  The app renders these statuses verbatim (unknown values normalize to
  `unknown`); it never recomputes trends client-side. The overview cache is
  scoped to the configured API base and schema version; partial, invalid,
  or timed-out refreshes never overwrite a complete cache.
- `GET /api/v1/stations?limit=200&offset=...` is paginated (`total` ~788).
  The client fetches every page, deduplicates by ID, fails closed on
  incomplete/partial pages, and searches name/river/ID locally over the
  cached catalog because the server-side `q` filter covers name and ID
  only.
- A station summary `latest` is the newest stored observation overall;
  missing locations/values/trends are `null`/omitted and map to
  unavailable placeholders (`NaN` in memory, `Option<f64>` in cache). Trend
  values are API-computed deltas (latest minus mean of the UTC calendar
  day N days earlier) and are displayed as provided.
- Station summaries also include top-level `characteristic_values`
  (shortname, longname, unit, finite value, optional `timespan_start`/
  `timespan_end`, `valid_from`, `occurrences`) and server-computed
  `navigation_state` (`state_mnw_mhw`/`state_nsw_hsw`). Summary `station`
  objects also include nullable main-flow `upstream_same_water_station_id` /
  `downstream_same_water_station_id` (plus primary and extra `connections`
  branch links that the app does not follow for dashboard navigation). The
  client drops entries with empty shortname or missing/null/non-finite values
  instead of defaulting to zero, preserves valid entries' order/metadata,
  normalizes missing/unrecognized states to `unknown`, and never recomputes
  navigation states locally. Station summaries are cached in a schema-versioned envelope
  scoped to the normalized API base; null/legacy payloads missing gauge
  fields load as empty/unknown, while unscoped legacy station cache files are
  ignored as cache misses to prevent cross-server data leakage. Gauge-height
  scales/chart thresholds use a shared case-insensitive, unit-compatible
  allowlist that excludes `TuGLW`/`TuRNW`/other depth or unknown shortnames;
  far historical extremes stay in reference values but do not flatten the
  contextual chart window.
- Deactivated/non-collectable stations can appear in the catalog list with
  no observations (`latest: null`); the dashboard shows unavailable
  placeholders. A summary may also omit/null `characteristic_values` or
  `navigation_state`; the dashboard then hides gauge/reference markers or
  shows Unknown while keeping the graph/legend usable.
- `GET /api/v1/waters/{water}/overview?period=P10D` returns canonical
  `water`, `generated_at`, `period`, `unit: "cm"`, and active stations in
  origin-to-mouth order using the compact map-overview station/status shape.
  The client percent-encodes the water as one path segment, validates the
  canonical echo with Unicode case folding (e.g. `STRASSE` ↔ `Straße`),
  requires period `P10D`, unit `cm`, active rows with valid station IDs
  matching the canonical water, and preserves exact API order. The cache is
  versioned and scoped by normalized API base plus exact trimmed requested
  water (case-sensitive, so `Rhein` and `RHEIN` never merge); corrupt,
  mismatched, or other-base/request entries are misses and failed/invalid
  refreshes preserve existing cache. Its cache commit happens on the main
  thread only after the request generation, requested water, and normalized
  API base still match. HTTP 404 `water not found` maps to `not_found`
  without clearing the selected station or setting global `needsConfig`;
  `route not found` stays a page-local configuration error and `station not
  found` remains station-specific.
- Error envelopes are `{"error": "..."}`; the client distinguishes genuine
  `station not found` 404s from `route not found` 404s using exact entity
  prefixes (not substring matching), maps `429` to rate limiting, `400` to
  invalid requests, and exposes stable error kinds to the C++ controller.
- Legacy UUID station selections migrate via `external_ids`; the summary
  endpoint is never called with an unmigrated UUID.
- Background cover refresh uses the Harbour-allowed `Nemo.KeepAlive 1.2`
  `BackgroundJob` at 15-minute system-aligned slots only while the cover is
  active and a configured station is selected. It makes one small summary
  request per due slot, skips duplicate requests while loading, validates
  summary completeness before publishing/caching, and commits cache entries
  only for the current request token after selection/base revalidation. Keep
  the last reading on failures; the existing `offline` label is shown only
  when displayed data came from cache.
