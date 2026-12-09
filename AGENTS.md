# Odysseus

Desktop assistant (Svelte UI in `app/ui`, Tauri/Rust shell in `app/src-tauri`) whose whole backend is Hermes Agent.

## Rules

- **Hermes is the whole backend** ([ADR 0001](docs/adr/0001-hermes-is-the-whole-backend.md)). Build nothing on the backend side: no Odysseus-own tools, memory, providers or servers. A feature Hermes lacks is dropped; add-ons are Hermes plugins, skills, MCP servers or toolsets; backend settings live in Hermes's `config.yaml` in the Hermes home.
- Odysseus uses its own Hermes home (`%APPDATA%\odysseus\hermes`), never the user's own Hermes setup.
- Use the words in [GLOSSARY.md](GLOSSARY.md) in code, docs, issues and UI text.
- Odysseus has no upstream: don't sync from or point at the project it started from.
- Windows first. Keep the UI building (`cd app && bun run check && bun run test`) and the shell checking (`cd app/src-tauri && cargo check`).

## Pointers

- Decisions: `docs/adr/`.
- Inherited docs in `docs/` (ARCHITECTURE, SPEC, USING, …) still describe the old built-in engine; trust the code and ADRs over them.
- Issues: GitHub Issues on `racstan/Odysseus` via `gh` (`docs/agents/issue-tracker.md`); triage labels in `docs/agents/triage-labels.md`; domain docs in `docs/agents/domain.md`.
