# Roadmap

## Goals

- [/] [Set up the Achilles repo](goals/repo-setup.md) ^repo-setup
  - outcome: Achilles repo on GitHub (racstan/Achilles), started from Winku f393a11 without its engine, renamed, with project files, glossary, ADR 0001, and building locally and in CI.
  - waiting on: hand tests
  - added: 2026-12-09T09:29:14.483Z by AI
  - updated: 2026-12-09T09:50:36.428Z by AI
- [/] [Every reply comes from Hermes](goals/hermes-backend.md) ^hermes-backend
  - outcome: Achilles works like Winku did (eyes, bar, bubble, wide, transcript, hotkeys, tray, attach, paste-back) but every reply, tool call and permission prompt comes from Hermes Agent over ACP.
  - waiting on: hand tests
  - added: 2026-12-09T09:56:04.417Z by AI
  - updated: 2026-12-09T12:01:08.080Z by AI
- [/] [Settings and add-ons come from Hermes](goals/hermes-settings-addons.md) ^hermes-settings-addons
  - outcome: Every backend setting (model and provider, memory, approvals, scheduled tasks) and every add-on (plugins, skills, MCP servers, toolsets) in Odysseus is read from and written to Hermes; settings.json keeps only frontend settings.
  - waiting on: hand tests
  - added: 2026-12-09T12:07:26.070Z by AI
  - updated: 2026-12-09T13:05:21.231Z by AI
- [/] [Hermes uses the computer](goals/computer-use.md) ^computer-use
  - outcome: Odysseus can switch on Hermes's own computer use, install cua-driver, and shows each computer action, its approvals and a stop while Hermes acts.
  - waiting on: hand tests
  - added: 2026-12-09T13:25:43.989Z by AI
  - updated: 2026-12-09T14:00:11.124Z by AI
- [ ] [Next version: voice through Hermes TTS](goals/voice-hermes-tts.md) ^voice-hermes-tts
  - outcome: Not in this version (the Developer's decision, 2026-12-09): in the next version, Odysseus speaks replies through Hermes's own TTS; voice input only if Hermes offers speech-to-text.
  - estimate: 6h
  - updated from: Winku-main at 2026-12-09T13:23:11.900Z
  - added: 2026-12-09T13:23:11.906Z by AI
- [/] [Fixes from first real use](goals/first-use-fixes.md) ^first-use-fixes
  - outcome: The five bugs found when 1.0.0 was first used by hand are fixed or explained.
  - waiting on: hand tests
  - added: 2026-12-09T14:57:06.251Z by AI
  - updated: 2026-12-09T15:08:35.149Z by AI
