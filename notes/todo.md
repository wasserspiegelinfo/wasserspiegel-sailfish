# Wasserspiegel — session notes / follow-ups

Current behavior and architecture are documented in `README.md`, capability
specs in `openspec/specs/`, and open work in the GitHub issue tracker below.
This file only keeps reusable build/deploy gotchas and pointers to open issues.

## Build/deploy gotchas

- `task build` uses `sfdk build --prepare` (needs a **clean git tree** —
  commit first). `sfdk build` without `--prepare` uses a stale source snapshot.
  Use `sfdk -c no-fix-version build --prepare` for local version checks; the
  default auto-version can contain branch names and fail Harbour validation.
- Sailfish sailjail `Permissions` is **semicolon-separated**
  (`Permissions=Internet;Location`), and the desktop `OrganizationName` must
  match the app's runtime org (`org.timgluz`) or cache/settings persistence
  breaks.
- Signing key must be **RSA** (SDK engine ships `gpg2` 2.0.4, no ed25519),
  and must be imported into the **build engine's** keyring. See
  `notes/harbour-packaging.md`.
- Translations `translations/*.ts` get rewritten by `lupdate` on every build
  (dirty tree) — commit them before `--prepare` and keep real German
  translations in `translations/harbour-wasserspiegel-de.ts`.
- `task engine:setup` must be re-run (or
  `sfdk engine set environment.forward=...` updated) when forwarded build
  env vars change.

## Open issues

- [#43](https://github.com/wasserspiegelinfo/wasserspiegel-sailfish/issues/43) — Map view: add reset zoom and visible refresh controls
- [#42](https://github.com/wasserspiegelinfo/wasserspiegel-sailfish/issues/42) — Centralize QML color scheme for light/dark themes
- [#32](https://github.com/wasserspiegelinfo/wasserspiegel-sailfish/issues/32) — bug: waterlevels on map overview and station overview differ
- [#31](https://github.com/wasserspiegelinfo/wasserspiegel-sailfish/issues/31) — migrate API to new Pegelonline endpoints
- [#30](https://github.com/wasserspiegelinfo/wasserspiegel-sailfish/issues/30) — Station notifications

See the full list at <https://github.com/wasserspiegelinfo/wasserspiegel-sailfish/issues>.
