# Fixes from first real use

## Tasks

- [x] Thinking chip shows new level at once ^t1
  - summary: Not reproduced: a live test against a real hermes-acp shows Hermes confirms every new level and the shell emits it, and the UI redraws the chip at once. The hotkey uses the same path. Fixed what was wrong nearby: a refusal (Hermes busy with a reply) was swallowed and pinned on the running reply; it now shows a toast.
  - code: `app/ui/src/main/Meta.svelte`
  - code: `app/ui/src/main/state.svelte.ts`
  - code: `app/ui/src/lib/mock.ts`
  - code: `app/ui/test/state.test.ts`
  - code: `app/src-tauri/src/hermes/acp.rs`
  - branch: main
  - tests: UI 271 pass, shell 182 pass, live test ok
  - estimate: 30m
  - finished: 2026-12-09T15:08:19.405Z
  - added: 2026-12-09T14:57:06.249Z by AI
  - updated: 2026-12-09T15:08:19.531Z by AI
- [x] Thread thinking level vs config ^t2
  - summary: Hermes by design: a thread where a level was picked keeps it (pinned per session); a thread that never picked follows agent.reasoning_effort, also on resume. A new thread starts at the config level, and the chip shows Hermes's reported level. Verified live; no code change.
  - code: `app/src-tauri/src/hermes/`
  - code: `app/src-tauri/src/hermes/acp.rs`
  - branch: main
  - estimate: 30m
  - finished: 2026-12-09T15:08:19.406Z
  - added: 2026-12-09T14:57:06.249Z by AI
  - updated: 2026-12-09T15:08:19.631Z by AI
- [x] Mouse click on the eyes ^t3
  - summary: A real click (browser pointer events) on the eyes opens the bar; the report came from Multimouse window messages, not a bug in Odysseus. No change.
  - code: `app/ui/src/head/Head.svelte`
  - branch: main
  - estimate: 20m
  - finished: 2026-12-09T15:08:19.406Z
  - added: 2026-12-09T14:57:06.249Z by AI
  - updated: 2026-12-09T15:08:19.726Z by AI
- [x] Hotkey labels show the leader ^t4
  - summary: Settings Actions and Keys and the thinking chip's tooltip show bindings with the leader applied (Ctrl+Alt+Shift+1); pressing the leader with a key in Settings stores it under Ctrl+Alt so the leader still applies.
  - code: `app/ui/src/settings/`
  - code: `app/ui/src/lib/hotkey.ts`
  - code: `app/ui/src/settings/App.svelte`
  - code: `app/ui/src/main/Meta.svelte`
  - code: `app/ui/test/hotkey.test.ts`
  - branch: main
  - estimate: 20m
  - finished: 2026-12-09T15:08:19.406Z
  - added: 2026-12-09T14:57:06.249Z by AI
  - updated: 2026-12-09T15:08:19.825Z by AI
- [x] First-launch window position ^t5
  - summary: By design: with no saved spot for the monitor setup, the pill goes to the primary monitor's right edge, a third down (ARCHITECTURE.md, unit-tested). Once moved, its spot is remembered per monitor setup. No change.
  - code: `app/src-tauri/src/`
  - branch: main
  - estimate: 15m
  - finished: 2026-12-09T15:08:19.407Z
  - added: 2026-12-09T14:57:06.249Z by AI
  - updated: 2026-12-09T15:08:19.923Z by AI

## Hand tests

- [ ] With nothing running, click the thinking chip a few times: it should show each new level at once. Then send a long message and click the chip while it answers: a short note should say the level changes when Hermes is idle. ^h1
  - task: ^t1
  - added: 2026-12-09T15:08:19.926Z by AI
- [ ] Click the eyes with your own mouse: the bar should open; click again to close it. ^h2
  - task: ^t3
  - added: 2026-12-09T15:08:19.933Z by AI
- [ ] Open Settings > Actions and Keys: every key should read Ctrl+Alt+Shift+..., and pressing Ctrl+Alt+Shift+1 should run Action 1. ^h3
  - task: ^t4
  - added: 2026-12-09T15:08:19.936Z by AI

## Decisions

- A thread keeps a thinking level picked in it after config changes: Hermes pins it per session by design; new threads start at the config level. ^c1
  - added: 2026-12-09T15:08:19.930Z by AI
