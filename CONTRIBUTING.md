# Contributing to Achilles

Thanks for helping. Achilles is a small project with one maintainer, so here is how to make your time count.

## Issues first

- **Bugs.** [Open a bug report](https://github.com/racstan/Achilles/issues/new?template=bug.yml) with the Achilles version or commit, your Windows version, your Hermes Agent version, and the steps to make it happen again.
- **Ideas.** [Open a feature idea](https://github.com/racstan/Achilles/issues/new?template=idea.yml). Achilles adds nothing on the backend side ([ADR 0001](docs/adr/0001-hermes-is-the-whole-backend.md)): an idea that needs a new backend feature belongs in Hermes Agent, as a Hermes plugin, skill, MCP server or toolset.
- **Pull requests.** Open an issue first and wait until we agree on the change. A PR that arrives without one may be closed, however good the code is.
- **Security problems** go through the private route in [SECURITY.md](SECURITY.md), never a public issue.

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Build from source

You need [Bun](https://bun.sh) 1.4, Rust (stable), and on Windows the WebView2 runtime and the MSVC build tools. To talk to it, you also need [Hermes Agent](https://github.com/NousResearch/hermes-agent) installed.

```sh
cd app
bun install
bun run dev        # runs the app with hot reload
bun run build      # release build with the installer
```

`bun run ui:dev` serves only the UI in a browser, with a mock shell. `bun run screenshots` captures it.

## Tests

```sh
cd app && bun run check && bun run test    # UI
cd app/src-tauri && cargo test             # shell
```

CI builds the Windows app on every pull request.

## Where things are

- [GLOSSARY.md](GLOSSARY.md) has the words the docs and code use, such as eyes, bar, thread and Hermes home. Please use them in issues and PRs too.
- [docs/adr/](docs/adr/) holds the decisions that shape Achilles.
- The other files in [docs/](docs/) were inherited and still describe the old built-in engine in places; they are being rewritten as Achilles moves onto Hermes Agent.
