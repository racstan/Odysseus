# Security

Odysseus drives Hermes Agent, which can run commands, read and write files, and see your screen, so security problems matter a lot here.

## Reporting a problem

Please don't open a public issue. Report it privately through [GitHub's private vulnerability reporting](https://github.com/racstan/Odysseus/security/advisories/new). Include what an attacker could do, the steps to reproduce it, and the Odysseus version (or commit).

You'll get a reply within a week. Once a fix ships, the advisory is published with credit to you, unless you'd rather stay anonymous.

## Supported versions

Odysseus has no releases yet. Until it does, only the `main` branch gets fixes.

## In scope

- Anything in the Odysseus app (`app/`) that lets a web page, file, clipboard entry or other content make Hermes Agent act without the user asking, or get around Hermes's approval prompts.
- Odysseus reading or changing a Hermes setup other than its own **Hermes home**.
- Data leaving the machine through Odysseus itself (not through Hermes).

## Out of scope

Problems in Hermes Agent itself: report those to [Nous Research's Hermes Agent](https://github.com/NousResearch/hermes-agent/security).
