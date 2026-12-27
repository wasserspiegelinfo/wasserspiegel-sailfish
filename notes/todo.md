# Wasserspiegel — session notes / follow-ups

## Current state (v0.5-1, GPS work on feature branch)

- Harbour validation: package `harbour-wasserspiegel`, `task check` passes
  (0 errors, known unstripped-binary warning only).
- Features: offline map landing page, station search (city/river) + recent
  stations, one-shot GPS nearby stations on map and picker, live dashboard
  with trend graph (24 h/3 d/10 d), Logs page, About page, active cover.
- Local build artifact: `RPMS/harbour-wasserspiegel-0.5-1.aarch64.rpm`
  (`sfdk -c no-fix-version build --prepare` needed to keep the spec version;
  `task build` auto-appends branch/git-describe versions that fail Harbour).
- Device checks performed: fresh GPS fix centers map with user marker,
  accuracy and top-3 nearby list; map nearby row previews with "from your
  location" distance; close returns to nearby list; picker GPS lookup,
  nearby list, selection and dashboard opening; revoked Location permission
  shows combined Settings/Retry guidance while manual map remains usable;
  app QSettings/logs contain no raw coordinates. GeoClue sometimes returns a
  recent hint and ends refinement quickly; Retry then delivered a fresh fix.

## Follow-up tasks

1. **GPS nearby-station lookup** — implemented in v0.5 with explicit
   one-shot C++ `QGeoPositionInfoSource` acquisition, top-3 results on the map
   and picker, `Permissions=Internet;Location`, and
   `QT += positioning` / `pkgconfig(Qt5Positioning)`. Current Harbour allows
   `Location` and C++ Qt Positioning; QML `QtPositioning`, `QtLocation`, and
   the deprecated positioning QML package remain unnecessary/disallowed.
   Device verification covered permission revoke/guidance and cached-hint
   vs fresh Retry behavior; remaining device checks are tracked in the
   OpenSpec tasks.
2. **On-disk `debug.log`** — resolved: written under Sailjail at
   `~/.cache/org.timgluz/harbour-wasserspiegel/debug.log` and persists across
   launches; README updated with the real path.
3. **"file is not stripped" warning** — cosmetic; strip the binary if wanted.

## Build/deploy gotchas (already solved, keep in mind)

- `task build` uses `sfdk build --prepare` (needs a **clean git tree** —
  commit first). `sfdk build` without `--prepare` uses a stale source snapshot.
  Use `sfdk -c no-fix-version build --prepare` for local version checks; the
  default auto-version can contain branch names and fail Harbour validation.
- Sailfish sailjail `Permissions` is **semicolon-separated**
  (`Permissions=Internet`), and the desktop `OrganizationName` must match
  the app's runtime org (`org.timgluz`) or cache/settings persistence breaks.
- Signing key must be **RSA** (SDK engine ships `gpg2` 2.0.4, no ed25519),
  and must be imported into the **build engine's** keyring. See
  `notes/harbour-packaging.md`.
- Translations `translations/*.ts` get rewritten by `lupdate` on every build
  (dirty tree) — commit them before `--prepare`.

## Quick commands

```sh
task build && task deploy      # build + install on phone
task screenshots               # pull + upscale store screenshots
task check                     # Harbour validator + rpmlint
task release                   # sign + verify + sha256
```
