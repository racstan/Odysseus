# Settings and add-ons come from Hermes

## Tasks

- [x] Study Hermes settings and add-on commands ^t1
  - summary: Hermes exposes models, plugins, skills, MCP, toolsets and cron as JSON through its documented gateway JSON-RPC (hermes gateway attach); config through hermes config get/set; sign-in through hermes auth add.
  - code: `C:/Programming/hermes-agent`
  - code: `C:/Programming/hermes-agent/tui_gateway`
  - code: `C:/Programming/hermes-agent/hermes_cli`
  - branch: main
  - estimate: 45m
  - time spent: 14m
  - started: 2026-12-09T12:07:29.574Z
  - finished: 2026-12-09T12:21:14.108Z
  - added: 2026-12-09T12:07:26.068Z by AI
  - updated: 2026-12-09T12:21:14.279Z by AI
- [/] Shell bridge to Hermes CLI ^t2
  - state: with a helper
  - summary: Rust commands that run the hermes CLI with the Odysseus HERMES_HOME and parse results; restart hermes-acp keeping the thread when needed.
  - code: `app/src-tauri/src/hermes/`
  - helper: Sonnet
  - helper branch: g3-settings-addons
  - estimate: 2h
  - timing since: 2026-12-09T12:21:14.108Z
  - started: 2026-12-09T12:21:14.108Z
  - added: 2026-12-09T12:07:26.068Z by AI
  - updated: 2026-12-09T12:21:14.110Z by AI
- [ ] Backend settings from Hermes ^t3
  - summary: Model/provider, memory, approvals and scheduled tasks read and written through Hermes; settings.json keeps only frontend settings, migrating leftovers once.
  - code: `app/src-tauri/src/settings.rs`
  - code: `app/ui/src/settings/`
  - estimate: 2h
  - added: 2026-12-09T12:07:26.068Z by AI
- [ ] Add-ons screen ^t4
  - summary: List, install, enable/disable and remove plugins, skills (with hub browsing), MCP servers and toolsets through Hermes commands.
  - code: `app/ui/src/settings/`
  - estimate: 2h
  - added: 2026-12-09T12:07:26.068Z by AI
- [x] Small fixes ^t5
  - summary: Licence line names PolyForm Noncommercial; the context meter clears when the thread changes; a resumed thread takes its title from Hermes's session list; clipboard history and its listeners removed, keeping only the own-mark bookkeeping (moved into clipboard.rs) that the clipboard summary needs.
  - code: `app/ui/src/settings/`
  - code: `app/ui/src/main/`
  - code: `app/src-tauri/src/clipboard_history.rs`
  - code: `app/ui/src/settings/App.svelte`
  - code: `app/ui/src/main/state.svelte.ts`
  - code: `app/src-tauri/src/hermes/acp.rs`
  - code: `app/src-tauri/src/clipboard.rs`
  - code: `app/src-tauri/src/platform/windows.rs`
  - code: `app/src-tauri/src/platform/linux.rs`
  - code: `app/src-tauri/src/platform/macos.rs`
  - commits: 72ad825
  - branch: main
  - tests: clippy clean, cargo test clipboard 7 passed, UI 254 passed
  - estimate: 45m
  - time spent: 4m
  - started: 2026-12-09T12:21:14.109Z
  - finished: 2026-12-09T12:24:45.219Z
  - added: 2026-12-09T12:07:26.068Z by AI
  - updated: 2026-12-09T12:24:45.407Z by AI
- [ ] Docs ^t6
  - summary: Describe settings and add-ons from Hermes.
  - code: `docs/ARCHITECTURE.md`
  - code: `docs/SPEC.md`
  - code: `docs/USING.md`
  - code: `GLOSSARY.md`
  - code: `CHANGELOG.md`
  - estimate: 30m
  - added: 2026-12-09T12:07:26.068Z by AI
- [ ] Check, run the app, merge and CI ^t7
  - summary: Full suites, clippy/fmt, real app on DISPLAY2 with screenshots, merge, push, CI green.
  - estimate: 1h
  - added: 2026-12-09T12:07:26.068Z by AI

## Decisions

- Odysseus talks to Hermes for settings through the gateway JSON-RPC (hermes gateway attach --json + WebSocket) and the hermes CLI, not the dashboard REST API (its token is internal). ^c1
  - added: 2026-12-09T12:21:14.284Z by AI
- Toolsets are switched with agent.disabled_toolsets (ACP has no hermes tools platform); add-on changes apply by restarting the gateway and hermes-acp, then resuming the thread. ^c2
  - added: 2026-12-09T12:21:14.287Z by AI
- Settings migration: memory off and askBeforeRunning to approvals manual only; model, keys, voice and search are not migrated. ^c3
  - added: 2026-12-09T12:21:14.291Z by AI
- clipboard_history.rs was not wholly unused: its record of Odysseus' own clipboard marks keeps restored, non-private copies readable. That part moved to clipboard.rs as OwnMarks; the 20-entry history and the three platform listeners were deleted. ^c4
  - added: 2026-12-09T12:24:45.415Z by AI

## Hand tests

- [ ] Open an old thread from History: the bar shows its title and the context meter is empty until the next reply. ^h1
  - task: ^t5
  - added: 2026-12-09T12:24:45.412Z by AI
