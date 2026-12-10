# Set up the repo (then called Achilles)

## Tasks

- [x] Copy Winku f393a11 and first commit ^t1
  - summary: git archive Winku f393a11 minus engine, .progressor, docs/audit, docs/research, docs/adr, Winku media; git init main; one commit.
  - code: `.`
  - commits: a3cf116
  - branch: main
  - uncommitted: yes
  - estimate: 20m
  - started: 2026-12-09T09:29:18.169Z
  - finished: 2026-12-09T09:29:35.904Z
  - added: 2026-12-09T09:29:14.480Z by AI
  - updated: 2026-12-09T09:29:36.058Z by AI
- [x] Rename Winku to Achilles ^t2
  - summary: Product name, identifier com.racstan.achilles, data folder, packages, UI strings; guard the engine start so the app launches without it.
  - code: `app/src-tauri`
  - code: `app/ui`
  - code: `app/package.json`
  - code: `app/ui/src/lib/protocol.ts`
  - branch: main
  - uncommitted: yes
  - estimate: 1h 30m
  - time spent: 5m
  - started: 2026-12-09T09:29:35.904Z
  - finished: 2026-12-09T09:34:14.984Z
  - added: 2026-12-09T09:29:14.480Z by AI
  - updated: 2026-12-09T09:34:15.407Z by AI
- [x] Project files, glossary, ADR ^t3
  - summary: PolyForm Noncommercial license, README, security, contributing, CoC, changelog, funding, templates, glossary, ADR 0001.
  - code: `LICENSE`
  - code: `README.md`
  - code: `SECURITY.md`
  - code: `CONTRIBUTING.md`
  - code: `CODE_OF_CONDUCT.md`
  - code: `CHANGELOG.md`
  - code: `.github`
  - code: `GLOSSARY.md`
  - code: `docs/adr/0001-hermes-is-the-whole-backend.md`
  - code: `CLAUDE.md`
  - code: `AGENTS.md`
  - code: `docs`
  - branch: main
  - uncommitted: yes
  - estimate: 1h
  - finished: 2026-12-09T09:34:14.985Z
  - added: 2026-12-09T09:29:14.480Z by AI
  - updated: 2026-12-09T09:34:15.739Z by AI
- [x] Windows CI workflow ^t4
  - summary: Trim Winku CI to a Windows Tauri build without engine steps.
  - code: `.github/workflows/ci.yml`
  - branch: main
  - uncommitted: yes
  - estimate: 30m
  - finished: 2026-12-09T09:34:14.986Z
  - added: 2026-12-09T09:29:14.480Z by AI
  - updated: 2026-12-09T09:34:16.005Z by AI
- [x] Verify and publish on GitHub ^t5
  - summary: UI build, cargo check, grep for leftovers, create public repo racstan/Achilles, check the Actions run.
  - code: `.`
  - commits: 9a000d5
  - branch: main
  - tests: UI check 0 errors, 270 UI tests, 243 shell tests, clippy clean, CI green
  - uncommitted: yes
  - estimate: 45m
  - time spent: 16m
  - started: 2026-12-09T09:34:14.986Z
  - finished: 2026-12-09T09:50:36.151Z
  - added: 2026-12-09T09:29:14.480Z by AI
  - updated: 2026-12-09T09:50:36.314Z by AI

## Decisions

- Dropped the agent-desktop sidecar, stage-engine/brand/readme-media scripts and release.yml: engine-only or Winku-branded; releases come later with Achilles' own updater key. ^c1
  - added: 2026-12-09T09:34:16.010Z by AI
- UI message types moved from engine/src/protocol.ts to app/ui/src/lib/protocol.ts until Goal 2 replaces them. ^c2
  - added: 2026-12-09T09:34:16.015Z by AI

## Hand tests

- [ ] Install or run Achilles next to Winku: both start, Achilles keeps its data in %APPDATA%\achilles, and note which hotkeys clash. ^h1
  - added: 2026-12-09T09:50:36.363Z by AI
