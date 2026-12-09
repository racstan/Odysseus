# 1. Hermes Agent is the whole backend

Date: 2026-12-09

## Status

Accepted

## Context

Achilles started from Winku: a Svelte UI and a Tauri/Rust shell, with a backend of its own (a Bun engine built on the pi agent SDK) that held the model providers, tools, memory, scheduled tasks and settings. Keeping that engine means maintaining a whole agent alongside the app.

Nous Research's [Hermes Agent](https://github.com/NousResearch/hermes-agent) already does that job: model providers, tools and toolsets, memory, skills, scheduled jobs, plugins and MCP, with its settings in `config.yaml`, and it speaks ACP over stdio.

## Decision

Hermes Agent is the whole backend of Achilles. Achilles is the desktop face: the UI and the shell that start Hermes and show what it does.

- Achilles builds nothing on the backend side: no tools, memory, providers, servers or protocols of its own.
- A Winku feature that Hermes lacks is dropped, not rebuilt.
- Add-ons are Hermes's own: plugins, skills, MCP servers and toolsets.
- Backend settings live in Hermes's `config.yaml`, in a **Hermes home** that belongs to Achilles (`%APPDATA%\achilles\hermes`), apart from the user's own Hermes setup.
- Achilles uses the official Hermes Agent install rather than bundling a fork.

## Alternatives considered

- **Keep the pi engine.** Least change to the app, but Achilles would keep maintaining a full agent (providers, tools, memory, scheduler) that Hermes already has, and fall behind it.
- **Hybrid: Hermes plus Achilles-own tools over MCP.** Hermes as the agent, with screen capture, clipboard, computer use and similar served by an Achilles MCP server. More features on day one, but it brings back a backend Achilles must build and maintain, and blurs where a feature lives. Those features should come from Hermes or its ecosystem instead.

## Consequences

- Winku features Hermes doesn't have (for example Visuals, Winku's own memory and profile, provider extensions, the built-in voice models) are gone until Hermes offers them.
- Achilles needs Hermes Agent installed; the app is useless without it.
- The shell's engine bridge is replaced by an ACP client that starts `hermes-acp` with `HERMES_HOME` set to the Hermes home.
- Settings screens read and write Hermes's configuration instead of an Achilles settings store, for everything on the backend side.
- Hermes upgrades bring new abilities to Achilles without app changes, and Hermes breaking changes can break Achilles.
