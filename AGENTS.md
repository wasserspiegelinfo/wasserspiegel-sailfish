# Agent Guide

Read these first:

- [`docs/review-learnings.md`](docs/review-learnings.md) — accumulated reusable lessons from
  plan and code reviews. Read it before planning, designing, or implementing any task; verify
  plans/specs/tasks against its checklist and record new reusable findings after reviews.
- [`openspec/config.yaml`](openspec/config.yaml) and `openspec/changes/` — OpenSpec project
  context, capability specs, designs, and implementation tasks.
- [`README.md`](README.md) and [`notes/`](notes/) — build/deploy workflow, Sailfish/Harbour
  packaging constraints, and known gotchas.

## Architecture

- `rust/` — **wasserspiegel-core**: networking client, serde models, domain mapping, JSON file
  cache, graph slicing/downsampling, all exposed to C++ through a `cxx` bridge.
- `src/` — thin C++ `AppController` glue: runs blocking bridge calls on `QtConcurrent` workers,
  exposes QML properties, persists settings via QSettings.
- `qml/` — Sailfish Silica UI: dashboard, station picker, settings, logs, about, active cover.
- Backend/API contract lives in the sibling repository `../wasserspiegel-api`; public read API
  is `https://api.wasserspiegel.info` under `/api/v1`.

## Commands

```bash
task test            # Rust unit + fixture tests (must stay offline)
task lint            # cargo fmt --check + clippy
task test:live       # Live API smoke tests (requires WASSERSPIEGEL_API, no token)
task smoke           # Host C++ bridge smoke test
task build           # Cross-build Rust core + sfdk build --prepare (needs clean git tree)
task deploy          # Install built RPM on phone
openspec validate <change> --strict
openspec status --change <change>
```

## Workflow

- Before planning or implementing: read `docs/review-learnings.md`, inspect relevant code and
  the API source/specs, and apply relevant lessons to requirements, design, and tasks.
- Use OpenSpec for changes: proposal, specs, design, tasks; run
  `openspec validate <change> --strict` before implementation.
- Keep tests offline: use fixture JSON, pure test seams, and temporary directories; never
  depend on live network in `task test`. Guard network tests as ignored/live.
- After any plan/PR review or implementation finding: add reusable lessons to
  `docs/review-learnings.md` (general rule, not just the one-off fix) and update the checklist
  when a new class of mistake is found.
- Sailfish specifics: `task build` uses `sfdk build --prepare` and requires a clean git tree
  (commit first); `lupdate` rewrites translation `.ts` files during build; keep actual German
  translations in `translations/harbour-wasserspiegel-de.ts`; `task engine:setup` must be
  re-run (or `sfdk engine set environment.forward=...` updated) when forwarded build env vars
  change.
- Before finishing a change, verify each relevant checklist item in `docs/review-learnings.md`
  is applied or consciously ruled out, and run the agreed offline/live verification.
