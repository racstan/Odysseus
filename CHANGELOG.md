# Changelog

All notable changes to Odysseus are written down here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Odysseus uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Renamed the product from Achilles to Odysseus: repository racstan/Odysseus, app identifier `com.racstan.odysseus`, data folder `%APPDATA%\odysseus` and Hermes home `%APPDATA%\odysseus\hermes`.

### Added

- Replies from Hermes Agent over ACP, with the reasoning, tool steps and context meter, and a Hermes status card in the bar (not installed, starting, stopped and retrying).
- Permission prompts from Hermes, answered in the bubble.
- Steer: a message sent during a reply goes to Hermes at its next step. Cancel stops a reply.
- Threads as Hermes sessions, resumed after a restart, and History listing Hermes sessions with search and "Restore as current".
- First-launch credentials copy: offers to copy the model and keys from the user's own Hermes into Odysseus' Hermes home, never showing or logging them.
- The default leader key is now `Ctrl+Alt+Shift`, so Odysseus can run beside Winku.
- The Odysseus repository: the desktop app (Svelte UI and Tauri shell) with Hermes Agent chosen as the whole backend ([ADR 0001](docs/adr/0001-hermes-is-the-whole-backend.md)).
- Windows build in GitHub Actions.

### Removed

- Until Hermes offers them (voice comes back through Hermes's speech support): visuals, Odysseus' own memory, the profile and skills screens and memory undo, provider extensions and the model and provider settings, voice (talk and speech), web search keys, Winku's scheduler (Hermes's cron does tasks), computer use, and "Ask before running" with Always allowed (Hermes's `approvals.mode` takes their place).
